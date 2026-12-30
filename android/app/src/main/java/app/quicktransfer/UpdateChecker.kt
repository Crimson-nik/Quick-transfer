package app.quicktransfer

import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale

data class AppUpdateInfo(
    val versionCode: Int,
    val versionName: String,
    val apkName: String,
    val apkUrl: String,
    val sha256: String,
    val notes: String,
    val certSha256: String = "",
)

sealed class UpdateCheckResult {
    data class Available(val info: AppUpdateInfo) : UpdateCheckResult()
    data class UpToDate(val currentVersionName: String) : UpdateCheckResult()
    data class Failed(val message: String) : UpdateCheckResult()
}

sealed class UpdateDownloadState {
    data object Idle : UpdateDownloadState()
    data class Downloading(
        val info: AppUpdateInfo,
        val progress: Float,
        val bytesDone: Long,
        val totalBytes: Long,
    ) : UpdateDownloadState()
    data class Ready(val info: AppUpdateInfo, val apkFile: File) : UpdateDownloadState()
    data class Failed(val info: AppUpdateInfo, val message: String) : UpdateDownloadState()
}

object UpdateChecker {
    const val UPDATE_JSON_URL =
        "https://github.com/Crimson-nik/Quick-transfer/releases/download/android-latest/update.json"

    private const val PREFS = "quicktransfer_prefs"
    private const val K_CODE = "pending_update_code"
    private const val K_NAME = "pending_update_name"
    private const val K_APK = "pending_update_apk"
    private const val K_URL = "pending_update_url"
    private const val K_SHA = "pending_update_sha"
    private const val K_NOTES = "pending_update_notes"
    private const val K_CERT = "pending_update_cert"

    fun updatesDir(context: Context): File = File(context.filesDir, "updates").apply { mkdirs() }

    fun apkFileFor(context: Context, info: AppUpdateInfo): File =
        File(updatesDir(context), info.apkName.ifBlank { "QuickTransfer-v${info.versionName}.apk" })

    fun partFileFor(context: Context, info: AppUpdateInfo): File =
        File(updatesDir(context), "${info.apkName.ifBlank { "QuickTransfer-v${info.versionName}.apk" }}.part")

    fun currentVersion(context: Context): Pair<Int, String> = runCatching {
        val pkgInfo = context.packageManager.getPackageInfo(context.packageName, 0)
        val code = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            pkgInfo.longVersionCode.toInt()
        } else {
            @Suppress("DEPRECATION")
            pkgInfo.versionCode
        }
        code to (pkgInfo.versionName ?: "0.2.0")
    }.getOrDefault(1 to "0.2.0")

    private fun certSha256Of(pkgInfo: PackageInfo?): String {
        if (pkgInfo == null) return ""
        val sigBytes = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val signingInfo = pkgInfo.signingInfo ?: return ""
            if (signingInfo.hasMultipleSigners()) {
                signingInfo.apkContentsSigners.firstOrNull()?.toByteArray()
            } else {
                signingInfo.signingCertificateHistory.firstOrNull()?.toByteArray()
            }
        } else {
            @Suppress("DEPRECATION")
            pkgInfo.signatures?.firstOrNull()?.toByteArray()
        } ?: return ""
        return runCatching {
            MessageDigest.getInstance("SHA-256").digest(sigBytes)
                .joinToString("") { String.format(Locale.US, "%02X", it) }
        }.getOrDefault("")
    }

    fun signingCertSha256(context: Context): String = runCatching {
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            PackageManager.GET_SIGNING_CERTIFICATES
        } else {
            @Suppress("DEPRECATION")
            PackageManager.GET_SIGNATURES
        }
        certSha256Of(context.packageManager.getPackageInfo(context.packageName, flags))
    }.getOrDefault("")

    fun archiveCertAndVersion(context: Context, apkFile: File): Pair<Int, String>? = runCatching {
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            PackageManager.GET_SIGNING_CERTIFICATES
        } else {
            @Suppress("DEPRECATION")
            PackageManager.GET_SIGNATURES
        }
        @Suppress("DEPRECATION")
        val info = context.packageManager.getPackageArchiveInfo(apkFile.absolutePath, flags)
        if (info == null) {
            null
        } else {
            val verCode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                info.longVersionCode.toInt()
            } else {
                @Suppress("DEPRECATION")
                info.versionCode
            }
            verCode to certSha256Of(info)
        }
    }.getOrNull()

    fun savePending(context: Context, info: AppUpdateInfo) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putInt(K_CODE, info.versionCode)
            .putString(K_NAME, info.versionName)
            .putString(K_APK, info.apkName)
            .putString(K_URL, info.apkUrl)
            .putString(K_SHA, info.sha256)
            .putString(K_NOTES, info.notes)
            .putString(K_CERT, info.certSha256)
            .apply()
    }

    fun loadPending(context: Context): AppUpdateInfo? {
        val p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val code = p.getInt(K_CODE, 0)
        val url = p.getString(K_URL, null) ?: return null
        if (code <= 0 || !url.startsWith("https://", ignoreCase = true)) return null
        return AppUpdateInfo(
            versionCode = code,
            versionName = p.getString(K_NAME, "latest") ?: "latest",
            apkName = p.getString(K_APK, "QuickTransfer-latest.apk") ?: "QuickTransfer-latest.apk",
            apkUrl = url,
            sha256 = p.getString(K_SHA, "") ?: "",
            notes = p.getString(K_NOTES, "") ?: "",
            certSha256 = p.getString(K_CERT, "") ?: "",
        )
    }

    fun clearPending(context: Context, deleteFiles: Boolean = true) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .remove(K_CODE).remove(K_NAME).remove(K_APK)
            .remove(K_URL).remove(K_SHA).remove(K_NOTES).remove(K_CERT)
            .apply()
        if (deleteFiles) {
            runCatching { updatesDir(context).listFiles()?.forEach { if (it.isFile) it.delete() } }
        }
    }

    fun verifySha256(file: File, expectedHex: String): Boolean {
        if (expectedHex.isBlank()) return true
        return runCatching {
            val digest = MessageDigest.getInstance("SHA-256")
            FileInputStream(file).use { input ->
                val buf = ByteArray(32 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    digest.update(buf, 0, n)
                }
            }
            val actual = digest.digest().joinToString("") { String.format(Locale.US, "%02x", it) }
            actual.equals(expectedHex.trim(), ignoreCase = true)
        }.getOrDefault(false)
    }

    /**
     * Returns a verified already-downloaded APK on disk if one is newer than the installed app.
     * Also cleans up obsolete files once the update has actually been installed.
     */
    fun getReadyUpdate(context: Context): Pair<AppUpdateInfo, File>? {
        val (curCode, _) = currentVersion(context)
        val pending = loadPending(context) ?: return null
        if (curCode >= pending.versionCode) {
            clearPending(context, deleteFiles = true)
            return null
        }
        val apk = apkFileFor(context, pending)
        if (!apk.exists() || apk.length() <= 1024L) return null
        if (!verifySha256(apk, pending.sha256)) {
            apk.delete()
            return null
        }
        return pending to apk
    }

    suspend fun checkForUpdate(context: Context): UpdateCheckResult = withContext(Dispatchers.IO) {
        val (curCode, curName) = currentVersion(context)
        // Clean obsolete cached APKs if already installed
        getReadyUpdate(context)
        try {
            val conn = (URL(UPDATE_JSON_URL).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = true
                connectTimeout = 7000
                readTimeout = 7000
                setRequestProperty("Accept", "application/json")
                setRequestProperty("Cache-Control", "no-cache")
            }
            val code = conn.responseCode
            if (code !in 200..299) {
                conn.disconnect()
                return@withContext UpdateCheckResult.Failed(
                    if (code == 404) "No published release found yet."
                    else "Update server returned HTTP $code",
                )
            }
            val body = conn.inputStream.bufferedReader().use { it.readText() }
            conn.disconnect()
            val obj = JSONObject(body)
            val info = AppUpdateInfo(
                versionCode = obj.optInt("versionCode", 0),
                versionName = obj.optString("versionName", "latest"),
                apkName = obj.optString("apkName", "QuickTransfer-latest.apk"),
                apkUrl = obj.optString("apkUrl", ""),
                sha256 = obj.optString("sha256", ""),
                notes = obj.optString("notes", ""),
                certSha256 = obj.optString("certSha256", ""),
            )
            if (!info.apkUrl.startsWith("https://", ignoreCase = true)) {
                return@withContext UpdateCheckResult.Failed("Insecure update URL rejected (HTTPS required).")
            }
            if (info.versionCode > curCode) {
                val existingPending = loadPending(context)
                if (existingPending != null && existingPending.versionCode != info.versionCode) {
                    clearPending(context, deleteFiles = true)
                }
                savePending(context, info)
                UpdateCheckResult.Available(info)
            } else {
                clearPending(context, deleteFiles = true)
                UpdateCheckResult.UpToDate(curName)
            }
        } catch (e: Exception) {
            UpdateCheckResult.Failed(e.message ?: "Could not check for updates.")
        }
    }

    /**
     * Launches the Android package installer for an already-downloaded verified APK.
     * Never deletes the APK so returning from Play Protect / messages still shows "Install".
     */
    fun launchInstaller(context: Context, info: AppUpdateInfo, apkFile: File): Result<String> = runCatching {
        if (!apkFile.exists() || apkFile.length() <= 1024L) {
            error("Downloaded APK not found — please tap Download.")
        }
        val (curCode, curName) = currentVersion(context)
        val curCert = signingCertSha256(context)
        val archive = archiveCertAndVersion(context, apkFile)
        if (archive != null) {
            val (apkCode, apkCert) = archive
            if (apkCode < curCode) {
                error("Cannot downgrade from v$curName (build $curCode) to build $apkCode.")
            }
            if (curCert.isNotBlank() && apkCert.isNotBlank() && !curCert.equals(apkCert, ignoreCase = true)) {
                error(
                    "Signing key mismatch — Android blocks in-place updates when the signing certificate changes.\n\n" +
                        "Installed key: ${curCert.take(8)}…\n" +
                        "Update v${info.versionName} key: ${apkCert.take(8)}…\n\n" +
                        "This happens once when moving from a feature branch APK to main (or if GitHub Actions cache resets). " +
                        "Uninstall QuickTransfer once and install v${info.versionName} cleanly — future main builds will update in-place.",
                )
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !context.packageManager.canRequestPackageInstalls()
        ) {
            val permIntent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                data = Uri.parse("package:${context.packageName}")
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(permIntent)
            return@runCatching "Allow 'Install unknown apps' for QuickTransfer, then tap Install v${info.versionName} again."
        }
        val apkUri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apkFile,
        )
        val installIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(apkUri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(installIntent)
        "Installer opened for v${info.versionName}."
    }
}

/**
 * Process-scoped resumable APK downloader that survives minimizing the app, switching tabs,
 * reading notifications, and Play Protect scanning interruptions.
 */
object UpdateDownloadManager {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _state = MutableStateFlow<UpdateDownloadState>(UpdateDownloadState.Idle)
    val state: StateFlow<UpdateDownloadState> = _state.asStateFlow()

    @Volatile
    private var activeJob: Job? = null

    fun hydrate(context: Context) {
        val cur = _state.value
        if (cur is UpdateDownloadState.Downloading) return
        val ready = UpdateChecker.getReadyUpdate(context.applicationContext)
        if (ready != null) {
            _state.value = UpdateDownloadState.Ready(ready.first, ready.second)
        } else if (cur is UpdateDownloadState.Ready) {
            _state.value = UpdateDownloadState.Idle
        }
    }

    fun startOrResume(
        context: Context,
        info: AppUpdateInfo,
        forceRedownload: Boolean = false,
        autoOpenInstaller: Boolean = true,
    ) {
        val appCtx = context.applicationContext
        if (activeJob?.isActive == true) return
        if (!forceRedownload) {
            val ready = UpdateChecker.getReadyUpdate(appCtx)
            if (ready != null && ready.first.versionCode == info.versionCode) {
                _state.value = UpdateDownloadState.Ready(ready.first, ready.second)
                if (autoOpenInstaller) {
                    UpdateChecker.launchInstaller(appCtx, ready.first, ready.second)
                }
                return
            }
        } else {
            runCatching { UpdateChecker.apkFileFor(appCtx, info).delete() }
            runCatching { UpdateChecker.partFileFor(appCtx, info).delete() }
        }

        UpdateChecker.savePending(appCtx, info)
        QuickTransferService.ensureRunning(appCtx)

        activeJob = scope.launch {
            try {
                if (!info.apkUrl.startsWith("https://", ignoreCase = true)) {
                    error("Insecure APK download URL rejected (HTTPS required).")
                }
                val finalFile = UpdateChecker.apkFileFor(appCtx, info)
                val partFile = UpdateChecker.partFileFor(appCtx, info)
                var offset = if (partFile.exists() && !forceRedownload) partFile.length() else 0L

                val conn = (URL(info.apkUrl).openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = true
                    connectTimeout = 15000
                    readTimeout = 30000
                    if (offset > 0L) {
                        setRequestProperty("Range", "bytes=$offset-")
                    }
                }
                val code = conn.responseCode
                val resumed = (code == HttpURLConnection.HTTP_PARTIAL && offset > 0L)
                if (!resumed && code !in 200..299) {
                    conn.disconnect()
                    // If existing .part was larger than remote or invalid range, retry clean
                    if (code == 416) partFile.delete()
                    error("Download failed (HTTP $code).")
                }
                if (!resumed) offset = 0L

                val remaining = conn.contentLengthLong.coerceAtLeast(0L)
                val total = if (remaining > 0L) offset + remaining else 0L
                var received = offset
                var lastPct = -1
                var lastNotifMs = 0L

                _state.value = UpdateDownloadState.Downloading(
                    info = info,
                    progress = if (total > 0L) (received.toFloat() / total.toFloat()).coerceIn(0f, 1f) else 0f,
                    bytesDone = received,
                    totalBytes = total,
                )

                conn.inputStream.use { input ->
                    FileOutputStream(partFile, resumed).use { output ->
                        val buf = ByteArray(32 * 1024)
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            output.write(buf, 0, n)
                            received += n
                            val frac = if (total > 0L) (received.toFloat() / total.toFloat()).coerceIn(0f, 1f) else 0f
                            val pct = (frac * 100f).toInt()
                            val now = System.currentTimeMillis()
                            if (pct != lastPct || now - lastNotifMs > 500L) {
                                lastPct = pct
                                lastNotifMs = now
                                _state.value = UpdateDownloadState.Downloading(info, frac, received, total)
                                QuickTransferService.updateStatus(
                                    appCtx,
                                    "Downloading update v${info.versionName} ($pct%)",
                                    progressPct = pct,
                                )
                            }
                        }
                    }
                }
                conn.disconnect()

                if (!UpdateChecker.verifySha256(partFile, info.sha256)) {
                    partFile.delete()
                    error("SHA-256 verification failed. Tap Retry to download again.")
                }

                if (finalFile.exists()) finalFile.delete()
                if (!partFile.renameTo(finalFile)) {
                    partFile.copyTo(finalFile, overwrite = true)
                    partFile.delete()
                }

                _state.value = UpdateDownloadState.Ready(info, finalFile)
                QuickTransferService.updateStatus(
                    appCtx,
                    "Update v${info.versionName} ready — tap to install",
                    progressPct = -1,
                )
                if (autoOpenInstaller) {
                    UpdateChecker.launchInstaller(appCtx, info, finalFile)
                }
            } catch (e: Exception) {
                QuickTransferService.updateStatus(appCtx, "Ready to send & receive on Wi-Fi", progressPct = -1)
                _state.value = UpdateDownloadState.Failed(info, e.message ?: "Update download interrupted.")
            }
        }
    }
}
