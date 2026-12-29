package app.quicktransfer

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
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
)

sealed class UpdateCheckResult {
    data class Available(val info: AppUpdateInfo) : UpdateCheckResult()
    data class UpToDate(val currentVersionName: String) : UpdateCheckResult()
    data class Failed(val message: String) : UpdateCheckResult()
}

object UpdateChecker {
    const val UPDATE_JSON_URL =
        "https://github.com/Crimson-nik/Quick-transfer/releases/download/android-latest/update.json"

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

    suspend fun checkForUpdate(context: Context): UpdateCheckResult = withContext(Dispatchers.IO) {
        val (curCode, curName) = currentVersion(context)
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
                    if (code == 404) "No published release found yet (push to GitHub once to create android-latest)."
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
            )
            if (!info.apkUrl.startsWith("https://", ignoreCase = true)) {
                return@withContext UpdateCheckResult.Failed("Insecure update URL rejected (HTTPS required).")
            }
            if (info.versionCode > curCode) {
                UpdateCheckResult.Available(info)
            } else {
                UpdateCheckResult.UpToDate(curName)
            }
        } catch (e: Exception) {
            UpdateCheckResult.Failed(e.message ?: "Could not check for updates.")
        }
    }

    suspend fun downloadAndInstall(
        context: Context,
        info: AppUpdateInfo,
        onProgress: (Float) -> Unit,
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
                !context.packageManager.canRequestPackageInstalls()
            ) {
                val permIntent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                    data = Uri.parse("package:${context.packageName}")
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                context.startActivity(permIntent)
                return@runCatching "Allow 'Install unknown apps' for QuickTransfer, then tap Install again."
            }

            if (!info.apkUrl.startsWith("https://", ignoreCase = true)) {
                error("Insecure APK download URL rejected (HTTPS required).")
            }
            val dir = File(context.cacheDir, "updates").apply { mkdirs() }
            // Keep cache tidy by removing older downloaded APKs
            dir.listFiles()?.forEach { old -> if (old.isFile) old.delete() }
            val outFile = File(dir, info.apkName.ifBlank { "QuickTransfer-update.apk" })

            val conn = (URL(info.apkUrl).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = true
                connectTimeout = 10000
                readTimeout = 30000
            }
            val code = conn.responseCode
            if (code !in 200..299) {
                conn.disconnect()
                error("Download failed (HTTP $code).")
            }
            val total = conn.contentLengthLong.coerceAtLeast(0L)
            val digest = MessageDigest.getInstance("SHA-256")
            var received = 0L
            conn.inputStream.use { input ->
                FileOutputStream(outFile).use { output ->
                    val buf = ByteArray(32 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                        digest.update(buf, 0, n)
                        received += n
                        if (total > 0L) {
                            onProgress((received.toFloat() / total.toFloat()).coerceIn(0f, 1f))
                        }
                    }
                }
            }
            conn.disconnect()

            if (info.sha256.isNotBlank()) {
                val actualHex = digest.digest().joinToString("") { String.format(Locale.US, "%02x", it) }
                if (!actualHex.equals(info.sha256.trim(), ignoreCase = true)) {
                    outFile.delete()
                    error("Downloaded APK failed SHA-256 verification. Please retry.")
                }
            }

            onProgress(1f)
            val apkUri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                outFile,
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
}
