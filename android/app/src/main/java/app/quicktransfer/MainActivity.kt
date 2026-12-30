package app.quicktransfer

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.PowerManager
import android.provider.Settings
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.content.MediaType
import androidx.compose.foundation.content.ReceiveContentListener
import androidx.compose.foundation.content.TransferableContent
import androidx.compose.foundation.content.consume
import androidx.compose.foundation.content.contentReceiver
import androidx.compose.foundation.content.hasMediaType
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import app.quicktransfer.data.*
import app.quicktransfer.ui.FilesTab
import app.quicktransfer.ui.FloatingPillNavBar
import app.quicktransfer.ui.ParticleRaysBackdrop
import app.quicktransfer.ui.PermissionsOnboardingDialog
import app.quicktransfer.ui.TransfersDialog
import app.quicktransfer.ui.qtTextFieldColors
import app.quicktransfer.util.BackgroundTransferManager
import app.quicktransfer.util.ClipboardPayload
import app.quicktransfer.util.FileActions
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale

// Theme tokens live in ThemeSystem.kt

class MainActivity : ComponentActivity() {
    private val deepLinkState = mutableStateOf<String?>(null)
    private val sharedUrisState = mutableStateOf<List<Uri>>(emptyList())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ContextCompat.startForegroundService(this, Intent(this, QuickTransferService::class.java))

        deepLinkState.value = extractPairingUri(intent)
        sharedUrisState.value = extractSharedUris(intent)
        val vaultDir = File(getExternalFilesDir(null) ?: filesDir, "vault").apply { mkdirs() }
        val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifEmpty { "Android Phone" }

        val initialTheme = QuickTransferThemes.load(this)

        setContent {
            var isDark by remember { mutableStateOf(initialTheme.isDark) }
            var themeMaterial by remember { mutableStateOf(initialTheme.material) }
            var themePalette by remember { mutableStateOf(initialTheme.paletteId) }
            var particleCount by remember { mutableIntStateOf(initialTheme.particleCount) }
            val tokens = remember(themePalette, isDark) {
                QuickTransferThemes.resolve(themePalette, isDark)
            }
            val surfaceColor = remember(tokens, themeMaterial, isDark) {
                QuickTransferThemes.surfaceColor(tokens, themeMaterial, isDark)
            }
            val scheme = if (isDark) {
                darkColorScheme(
                    primary = tokens.accent,
                    onPrimary = tokens.accentInk,
                    background = tokens.windowBg,
                    surface = surfaceColor,
                    onBackground = tokens.text,
                    onSurface = tokens.text,
                )
            } else {
                lightColorScheme(
                    primary = tokens.accent,
                    onPrimary = tokens.accentInk,
                    background = tokens.windowBg,
                    surface = surfaceColor,
                    onBackground = tokens.text,
                    onSurface = tokens.text,
                )
            }

            fun persist(
                nextDark: Boolean = isDark,
                nextMat: ThemeMaterial = themeMaterial,
                nextPal: String = themePalette,
                nextParticles: Int = particleCount,
            ) {
                isDark = nextDark
                themeMaterial = nextMat
                themePalette = nextPal
                particleCount = nextParticles
                QuickTransferThemes.save(this@MainActivity, nextDark, nextMat, nextPal, nextParticles)
            }

            MaterialTheme(colorScheme = scheme) {
                QuickTransferScreen(
                    activity = this,
                    deviceName = deviceName,
                    vaultDir = vaultDir.absolutePath,
                    pendingSharedUris = sharedUrisState.value,
                    onConsumeSharedUris = { sharedUrisState.value = emptyList() },
                    pendingDeepLink = deepLinkState.value,
                    onConsumeDeepLink = { deepLinkState.value = null },
                    isDark = isDark,
                    themeMaterial = themeMaterial,
                    themePalette = themePalette,
                    particleCount = particleCount,
                    tokens = tokens,
                    onSetDark = { persist(nextDark = it) },
                    onSetMaterial = { persist(nextMat = it) },
                    onSetPalette = { persist(nextPal = it) },
                    onSetParticleCount = { persist(nextParticles = it) },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        extractPairingUri(intent)?.let { deepLinkState.value = it }
        val shared = extractSharedUris(intent)
        if (shared.isNotEmpty()) {
            sharedUrisState.value = shared
        }
    }

    private fun extractPairingUri(intent: Intent?): String? {
        val data = intent?.data ?: return null
        return if (data.scheme == "quicktransfer" && data.host == "pair") {
            data.toString()
        } else {
            null
        }
    }

    private fun extractSharedUris(intent: Intent?): List<Uri> {
        if (intent == null) return emptyList()
        return when (intent.action) {
            Intent.ACTION_SEND -> {
                val uri = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(Intent.EXTRA_STREAM)
                }
                listOfNotNull(uri)
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val list = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM)
                }
                list ?: emptyList()
            }
            else -> emptyList()
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun QuickTransferScreen(
    activity: ComponentActivity,
    deviceName: String,
    vaultDir: String,
    pendingSharedUris: List<Uri>,
    onConsumeSharedUris: () -> Unit,
    pendingDeepLink: String?,
    onConsumeDeepLink: () -> Unit,
    isDark: Boolean,
    themeMaterial: ThemeMaterial,
    themePalette: String,
    particleCount: Int,
    tokens: PaletteTokens,
    onSetDark: (Boolean) -> Unit,
    onSetMaterial: (ThemeMaterial) -> Unit,
    onSetPalette: (String) -> Unit,
    onSetParticleCount: (Int) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var engineReady by remember { mutableStateOf(false) }
    var tab by remember { mutableIntStateOf(0) } // 0=Devices, 1=Files, 2=Connect, 3=Settings
    var selectedPeer by remember { mutableStateOf<PeerItem?>(null) }
    var pendingSendPaths by remember { mutableStateOf<List<String>>(emptyList()) }
    var confirmUnpairPeer by remember { mutableStateOf<PeerItem?>(null) }
    var showTransfers by remember { mutableStateOf(false) }
    var showOnboarding by remember { mutableStateOf(false) }
    var transferJobs by remember { mutableStateOf<List<TransferJobItem>>(emptyList()) }
    val prefs = remember { activity.getSharedPreferences("quicktransfer_prefs", Context.MODE_PRIVATE) }
    var conflictPolicy by remember {
        mutableStateOf(prefs.getString("conflict_policy", "auto_rename") ?: "auto_rename")
    }
    var peers by remember { mutableStateOf<List<PeerItem>>(emptyList()) }
    var discovered by remember { mutableStateOf<List<DiscoveredItem>>(emptyList()) }
    var pendingPairs by remember { mutableStateOf<List<PendingPairItem>>(emptyList()) }
    var outgoingPair by remember { mutableStateOf<OutgoingPairItem?>(null) }
    var messages by remember { mutableStateOf<List<ChatItem>>(emptyList()) }
    var peerOnlineMap by remember { mutableStateOf<Map<String, Boolean>>(emptyMap()) }
    var peerLatencyMap by remember { mutableStateOf<Map<String, Long?>>(emptyMap()) }
    var activeTransfers by remember { mutableStateOf<List<TransferProgressState>>(emptyList()) }
    var hasAllFilesAccess by remember {
        mutableStateOf(
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) Environment.isExternalStorageManager() else true,
        )
    }
    var hasNotifPerm by remember {
        mutableStateOf(
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
            } else true,
        )
    }
    var batteryUnrestricted by remember {
        mutableStateOf(
            runCatching {
                val pm = activity.getSystemService(Context.POWER_SERVICE) as PowerManager
                pm.isIgnoringBatteryOptimizations(activity.packageName)
            }.getOrDefault(false),
        )
    }
    val (appVersionCode, appVersionName) = remember { UpdateChecker.currentVersion(activity) }
    var installErrorDialog by remember { mutableStateOf<String?>(null) }
    var availableUpdate by remember { mutableStateOf(UpdateChecker.loadPending(activity)) }
    var updateStatus by remember { mutableStateOf("v$appVersionName (build $appVersionCode)") }
    var isCheckingUpdate by remember { mutableStateOf(false) }
    val downloadState by UpdateDownloadManager.state.collectAsState()
    var localIps by remember { mutableStateOf<List<String>>(emptyList()) }

    DisposableEffect(activity) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                UpdateDownloadManager.hydrate(activity)
                val readyNow = UpdateDownloadManager.state.value
                if (readyNow is UpdateDownloadState.Ready) {
                    availableUpdate = readyNow.info
                    updateStatus = "Downloaded & verified — ready to install v${readyNow.info.versionName}!"
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    hasAllFilesAccess = Environment.isExternalStorageManager()
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    hasNotifPerm = ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
                }
                batteryUnrestricted = runCatching {
                    val pm = activity.getSystemService(Context.POWER_SERVICE) as PowerManager
                    pm.isIgnoringBatteryOptimizations(activity.packageName)
                }.getOrDefault(false)
            }
        }
        activity.lifecycle.addObserver(observer)
        onDispose { activity.lifecycle.removeObserver(observer) }
    }
    var listenPort by remember { mutableIntStateOf(53318) }
    var statusText by remember { mutableStateOf("Starting engine…") }
    var isErrorBanner by remember { mutableStateOf(false) }
    var isScanning by remember { mutableStateOf(false) }
    var showFallback by remember { mutableStateOf(false) }
    var qrPin by remember { mutableStateOf("------") }
    var addrInput by remember { mutableStateOf("") }
    var pinInput by remember { mutableStateOf("") }
    var uriInput by remember { mutableStateOf("") }
    val msgFieldState = rememberTextFieldState()
    var showTrouble by remember { mutableStateOf(false) }
    var troubleText by remember { mutableStateOf("") }

    fun setStatus(msg: String, error: Boolean = false) {
        statusText = msg
        isErrorBanner = error
    }

    fun parseError(raw: String, fallback: String): String =
        runCatching { JSONObject(raw).optString("error").ifBlank { fallback } }.getOrDefault(fallback)

    fun refreshPeers() {
        scope.launch {
            val raw = QuickTransferBridge.listPeers()
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val arr = obj.optJSONArray("data") ?: JSONArray()
                    peers = buildList {
                        for (i in 0 until arr.length()) {
                            val p = arr.getJSONObject(i)
                            add(
                                PeerItem(
                                    deviceId = p.getString("device_id"),
                                    displayName = p.getString("display_name"),
                                    platform = p.optString("platform", "other"),
                                    lastIp = p.optString("last_ip", ""),
                                    lastPort = p.optInt("last_port", 53318),
                                ),
                            )
                        }
                    }
                }
            }
        }
    }

    fun refreshDiscovered() {
        scope.launch {
            val raw = QuickTransferBridge.listDiscovered()
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val arr = obj.optJSONArray("data") ?: JSONArray()
                    discovered = buildList {
                        for (i in 0 until arr.length()) {
                            val p = arr.getJSONObject(i)
                            add(
                                DiscoveredItem(
                                    deviceId = p.getString("device_id"),
                                    displayName = p.getString("display_name"),
                                    platform = p.optString("platform", "other"),
                                    certSha256 = p.optString("cert_sha256", ""),
                                    ip = p.optString("ip", ""),
                                    port = p.optInt("port", 53318),
                                    source = p.optString("source", "lan"),
                                ),
                            )
                        }
                    }
                }
            }
        }
    }

    fun refreshPendingPairs() {
        scope.launch {
            val raw = QuickTransferBridge.listPendingPairs()
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val arr = obj.optJSONArray("data") ?: JSONArray()
                    pendingPairs = buildList {
                        for (i in 0 until arr.length()) {
                            val r = arr.getJSONObject(i)
                            add(
                                PendingPairItem(
                                    requestId = r.getString("request_id"),
                                    deviceId = r.getString("device_id"),
                                    displayName = r.getString("display_name"),
                                    platform = r.optString("platform", "other"),
                                    sasCode = r.optString("sas_code", "------"),
                                    remoteIp = r.optString("remote_ip", ""),
                                ),
                            )
                        }
                    }
                }
            }
        }
    }

    fun refreshLocalIps() {
        scope.launch {
            val raw = QuickTransferBridge.getLocalIps()
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val arr = obj.optJSONArray("data") ?: JSONArray()
                    localIps = buildList {
                        for (i in 0 until arr.length()) add(arr.getString(i))
                    }
                }
            }
        }
    }

    fun refreshMessages(peerId: String) {
        scope.launch {
            val raw = QuickTransferBridge.listMessages(peerId)
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val arr = obj.optJSONArray("data") ?: JSONArray()
                    messages = buildList {
                        for (i in 0 until arr.length()) {
                            val row = arr.getJSONObject(i)
                            val m = row.getJSONObject("msg")
                            add(
                                ChatItem(
                                    msgId = m.getString("msg_id"),
                                    direction = m.getString("direction"),
                                    kind = m.getString("kind"),
                                    body = m.optString("body", ""),
                                    filename = if (m.isNull("original_filename")) null else m.optString("original_filename"),
                                    totalBytes = if (m.isNull("total_bytes")) null else m.optLong("total_bytes"),
                                    accessiblePath = if (row.isNull("accessible_path")) null else row.optString("accessible_path"),
                                    deliveryStatus = m.optString("delivery_status", "delivered"),
                                    createdAt = m.optLong("created_at", 0L),
                                ),
                            )
                        }
                    }
                }
            }
        }
    }

    fun refreshQr() {
        scope.launch {
            val raw = QuickTransferBridge.getQr()
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val data = obj.getJSONObject("data")
                    qrPin = data.getJSONObject("payload").optString("one_time_pin", "------")
                }
            }
        }
    }

    fun pairWithUri(rawUri: String) {
        val trimmed = rawUri.trim()
        if (trimmed.isEmpty()) {
            setStatus("Paste a quicktransfer:// connect link first.", error = true)
            return
        }
        scope.launch {
            setStatus("Connecting via link…")
            val raw = QuickTransferBridge.pairUri(trimmed)
            val obj = runCatching { JSONObject(raw) }.getOrNull()
            if (obj?.optBoolean("ok") == true) {
                val peerName = obj.optJSONObject("data")?.optString("display_name") ?: "Device"
                setStatus("Connected to $peerName!")
                uriInput = ""
                refreshPeers()
                tab = 0
            } else {
                setStatus(parseError(raw, "Could not connect. Check Wi-Fi/hotspot and PC firewall."), error = true)
                tab = 2
            }
        }
    }

    val qrScannerLauncher = rememberLauncherForActivityResult(ScanContract()) { result ->
        val contents = result.contents
        if (!contents.isNullOrBlank()) {
            pairWithUri(contents)
        }
    }

    fun launchQrScanner() {
        val opts = ScanOptions()
            .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            .setPrompt("Point at the QR code on QuickTransfer PC")
            .setBeepEnabled(false)
            .setOrientationLocked(false)
        qrScannerLauncher.launch(opts)
    }

    val cameraPermissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            launchQrScanner()
        } else {
            setStatus("Camera permission denied. Use Nearby Devices or paste the link instead.", error = true)
        }
    }

    val notifPermissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasNotifPerm = granted
    }

    fun startQrScan() {
        val granted = ContextCompat.checkSelfPermission(activity, Manifest.permission.CAMERA) ==
            PackageManager.PERMISSION_GRANTED
        if (granted) launchQrScanner() else cameraPermissionLauncher.launch(Manifest.permission.CAMERA)
    }

    fun refreshJobs() {
        scope.launch {
            val raw = QuickTransferBridge.listJobs()
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val arr = obj.optJSONArray("data") ?: JSONArray()
                    transferJobs = buildList {
                        for (i in 0 until arr.length()) {
                            val j = arr.getJSONObject(i)
                            add(
                                TransferJobItem(
                                    jobId = j.optString("job_id"),
                                    peerName = j.optString("peer_name", "Device"),
                                    direction = j.optString("direction", "recv"),
                                    relPath = j.optString("rel_path", "file"),
                                    totalBytes = j.optLong("total_bytes", 0L),
                                    bytesVerified = j.optLong("bytes_verified", 0L),
                                    status = j.optString("status", "done"),
                                ),
                            )
                        }
                    }
                }
            }
        }
    }

    fun sendPathsToPeer(targetPeer: PeerItem, paths: List<String>) {
        if (paths.isEmpty()) return
        selectedPeer = targetPeer
        setStatus("Sending ${paths.size} item(s) to ${targetPeer.displayName} in background…")
        BackgroundTransferManager.sendPaths(
            context = activity,
            peerId = targetPeer.deviceId,
            peerName = targetPeer.displayName,
            paths = paths,
        ) { okCount, total ->
            setStatus(
                if (okCount == total) "Sent $okCount item(s)!" else "Sent $okCount of $total item(s)",
                error = okCount < total,
            )
            refreshMessages(targetPeer.deviceId)
        }
    }

    fun sendUrisToPeer(targetPeer: PeerItem, uris: List<Uri>) {
        if (uris.isEmpty()) return
        setStatus("Sending ${uris.size} file(s) to ${targetPeer.displayName} in background…")
        BackgroundTransferManager.sendUris(
            context = activity,
            peerId = targetPeer.deviceId,
            peerName = targetPeer.displayName,
            uris = uris,
            hasAllFilesAccess = hasAllFilesAccess,
        ) { okCount, total ->
            setStatus(
                if (okCount == total) "Sent $okCount file(s)!" else "Sent $okCount of $total file(s)",
                error = okCount < total,
            )
            refreshMessages(targetPeer.deviceId)
        }
    }

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        val peer = selectedPeer ?: return@rememberLauncherForActivityResult
        sendUrisToPeer(peer, uris)
    }

    // Boot engine
    LaunchedEffect(Unit) {
        UpdateDownloadManager.hydrate(activity)
        val started = QuickTransferBridge.start(deviceName, vaultDir)
        runCatching {
            val obj = JSONObject(started)
            if (obj.optBoolean("ok")) {
                listenPort = obj.getJSONObject("data").optInt("port", 53318)
                engineReady = true
                QuickTransferBridge.setConflictPolicy(conflictPolicy)
                setStatus("Ready on Wi-Fi / Hotspot (port $listenPort)")
                refreshQr()
                refreshPeers()
                refreshDiscovered()
                refreshLocalIps()
                if (pendingSharedUris.isNotEmpty()) {
                    setStatus("Pick a device to send ${pendingSharedUris.size} shared file(s)")
                }
                if (!QuickTransferThemes.isOnboardingDone(activity)) {
                    if (!hasAllFilesAccess || !hasNotifPerm || !batteryUnrestricted) {
                        showOnboarding = true
                    } else {
                        QuickTransferThemes.setOnboardingDone(activity, true)
                    }
                }
            } else {
                setStatus(obj.optString("error", "Could not start engine"), error = true)
            }
        }
    }

    LaunchedEffect(engineReady, pendingSharedUris) {
        if (engineReady && pendingSharedUris.isNotEmpty()) {
            selectedPeer = null
            tab = 0
            setStatus("Ready to send ${pendingSharedUris.size} shared file(s) — tap a device")
        }
    }

    // Handle quicktransfer://pair deep link (even when opened from normal Camera app)
    LaunchedEffect(engineReady, pendingDeepLink) {
        if (engineReady && !pendingDeepLink.isNullOrBlank()) {
            val link = pendingDeepLink
            onConsumeDeepLink()
            pairWithUri(link)
        }
    }

    // Live polling for nearby devices + incoming 1-tap pair requests
    LaunchedEffect(engineReady) {
        while (engineReady) {
            refreshDiscovered()
            refreshPendingPairs()
            delay(2000)
        }
    }

    // Live peer Online / Offline & latency prober (auto-refreshes DHCP IP in Rust SQLite)
    LaunchedEffect(engineReady, peers) {
        while (engineReady && peers.isNotEmpty()) {
            try {
                val onlineNext = peerOnlineMap.toMutableMap()
                val latencyNext = peerLatencyMap.toMutableMap()
                for (p in peers) {
                    val res = QuickTransferBridge.checkPeerOnline(p.deviceId)
                    runCatching {
                        val obj = JSONObject(res)
                        if (obj.optBoolean("ok")) {
                            val d = obj.getJSONObject("data")
                            val isOn = d.optBoolean("online", false)
                            onlineNext[p.deviceId] = isOn
                            latencyNext[p.deviceId] = if (isOn && d.has("latency_ms")) d.optLong("latency_ms") else null
                        }
                    }
                }
                peerOnlineMap = onlineNext
                peerLatencyMap = latencyNext
            } catch (e: CancellationException) {
                throw e
            } catch (_: Throwable) {
                // Never crash UI loop on transient network/JNI errors
            }
            delay(5000)
        }
    }

    // Silent update check once on startup (reads update.json from android-latest release)
    LaunchedEffect(engineReady) {
        if (!engineReady) return@LaunchedEffect
        UpdateDownloadManager.hydrate(activity)
        val curReady = UpdateDownloadManager.state.value
        if (curReady is UpdateDownloadState.Ready) {
            availableUpdate = curReady.info
            updateStatus = "Downloaded & verified — ready to install v${curReady.info.versionName}!"
        }
        delay(2500)
        when (val result = UpdateChecker.checkForUpdate(activity)) {
            is UpdateCheckResult.Available -> {
                availableUpdate = result.info
                UpdateDownloadManager.hydrate(activity)
                val ds = UpdateDownloadManager.state.value
                updateStatus = if (ds is UpdateDownloadState.Ready && ds.info.versionCode == result.info.versionCode) {
                    "Downloaded & verified — ready to install v${result.info.versionName}!"
                } else {
                    "Update available: v${result.info.versionName}"
                }
            }
            is UpdateCheckResult.UpToDate -> {
                availableUpdate = null
                updateStatus = "Up to date (v${result.currentVersionName})"
            }
            is UpdateCheckResult.Failed -> {
                // Keep quiet on startup if offline (and preserve any downloaded Ready APK!)
            }
        }
    }

    // Live transfer progress + speed (MB/s) + ETA poller
    val currentSelectedPeer by rememberUpdatedState(selectedPeer)
    LaunchedEffect(engineReady) {
        var lastNotifText = ""
        while (engineReady) {
            var hasActive = false
            try {
                val raw = QuickTransferBridge.pollTransferProgress()
                runCatching {
                    val obj = JSONObject(raw)
                    if (obj.optBoolean("ok")) {
                        val arr = obj.optJSONArray("data") ?: JSONArray()
                        val parsed = buildList {
                            for (i in 0 until arr.length()) {
                                val it = arr.getJSONObject(i)
                                add(
                                    TransferProgressState(
                                        jobId = it.optString("job_id"),
                                        peerId = it.optString("peer_id"),
                                        direction = it.optString("direction", "send"),
                                        filename = it.optString("filename", "file"),
                                        bytesDone = it.optLong("bytes_done", 0L),
                                        totalBytes = it.optLong("total_bytes", 0L),
                                        bytesPerSec = it.optDouble("bytes_per_sec", 0.0),
                                        etaSecs = it.optLong("eta_secs", 0L),
                                        done = it.optBoolean("done", false),
                                    ),
                                )
                            }
                        }
                        val running = parsed.filter { !it.done }
                        hasActive = running.isNotEmpty()
                        activeTransfers = parsed
                        val notifText = if (running.isNotEmpty()) {
                            val first = running.first()
                            val pct = if (first.totalBytes > 0L) ((first.bytesDone * 100L) / first.totalBytes).coerceIn(0, 100) else 0
                            if (running.size == 1) {
                                "${if (first.direction == "send") "Sending" else "Receiving"} ${first.filename} ($pct%)"
                            } else {
                                "${running.size} active transfers · ${first.filename} ($pct%)"
                            }
                        } else {
                            "Ready to send & receive on Wi-Fi"
                        }
                        val dlNow = UpdateDownloadManager.state.value
                        val dlOwnsNotif = dlNow is UpdateDownloadState.Downloading || dlNow is UpdateDownloadState.Ready
                        if (!dlOwnsNotif && notifText != lastNotifText) {
                            lastNotifText = notifText
                            QuickTransferService.updateStatus(activity, notifText)
                        }
                        val activePeer = currentSelectedPeer
                        if (parsed.any { it.done } && activePeer != null) {
                            refreshMessages(activePeer.deviceId)
                        }
                    }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Throwable) {
            }
            delay(if (hasActive) 250 else 900)
        }
    }

    // Poll outgoing 1-tap pair request until receiver accepts or declines
    LaunchedEffect(outgoingPair) {
        val req = outgoingPair ?: return@LaunchedEffect
        repeat(120) {
            delay(1200)
            val raw = QuickTransferBridge.pollPairStatus(req.addr, req.pinnedFp, req.requestId)
            val obj = runCatching { JSONObject(raw) }.getOrNull() ?: return@repeat
            if (!obj.optBoolean("ok")) return@repeat
            val data = obj.optJSONObject("data") ?: return@repeat
            when (data.optString("status")) {
                "accepted" -> {
                    outgoingPair = null
                    setStatus("Connected to ${req.peerName}!")
                    refreshPeers()
                    tab = 0
                    return@LaunchedEffect
                }
                "declined" -> {
                    outgoingPair = null
                    setStatus("${req.peerName} declined the connection request.", error = true)
                    return@LaunchedEffect
                }
                "expired" -> {
                    outgoingPair = null
                    setStatus("Pairing request expired. Tap the device again.", error = true)
                    return@LaunchedEffect
                }
            }
        }
    }

    // Global Incoming 1-Tap Pair Request Modal
    val incoming = pendingPairs.firstOrNull()
    if (incoming != null) {
        AlertDialog(
            onDismissRequest = {
                scope.launch {
                    QuickTransferBridge.respondPair(incoming.requestId, false)
                    refreshPendingPairs()
                }
            },
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("Connect with ${incoming.displayName}?", color = tokens.text) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("${incoming.platform} · ${incoming.remoteIp.ifBlank { "Same Wi-Fi" }}")
                    Text(
                        "Verify this code matches on the other screen:",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Text(
                        incoming.sasCode,
                        fontSize = 30.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        letterSpacing = 4.sp,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
            },
            confirmButton = {
                Button(onClick = {
                    scope.launch {
                        val res = QuickTransferBridge.respondPair(incoming.requestId, true)
                        val obj = runCatching { JSONObject(res) }.getOrNull()
                        if (obj?.optBoolean("ok") == true) {
                            setStatus("Connected to ${incoming.displayName}!")
                            refreshPeers()
                            tab = 0
                        } else {
                            setStatus(parseError(res, "Could not accept request"), error = true)
                        }
                        refreshPendingPairs()
                    }
                }) { Text("Accept") }
            },
            dismissButton = {
                TextButton(onClick = {
                    scope.launch {
                        QuickTransferBridge.respondPair(incoming.requestId, false)
                        refreshPendingPairs()
                    }
                }) { Text("Decline") }
            },
        )
    }

    // Outgoing 1-Tap Pair Waiting Modal
    val waiting = outgoingPair
    if (waiting != null) {
        AlertDialog(
            onDismissRequest = { outgoingPair = null },
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("Waiting for ${waiting.peerName}…", color = tokens.text) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Tap Accept on ${waiting.peerName} and confirm this matching code:")
                    Text(
                        waiting.sasCode,
                        fontSize = 30.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        letterSpacing = 4.sp,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { outgoingPair = null }) { Text("Cancel") }
            },
        )
    }

    val bgBrush = QuickTransferThemes.backgroundBrush(tokens, themeMaterial)
    val cardBorderColor = QuickTransferThemes.borderColor(tokens, themeMaterial, isDark)
    val navBgColor = QuickTransferThemes.navColor(tokens, themeMaterial, isDark)
    val glassBorder = BorderStroke(1.dp, cardBorderColor)

    // Unpair Confirmation Modal
    val unpairTarget = confirmUnpairPeer
    if (unpairTarget != null) {
        AlertDialog(
            onDismissRequest = { confirmUnpairPeer = null },
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("Unpair ${unpairTarget.displayName}?", color = tokens.text) },
            text = { Text("This removes the trusted certificate and pairing token. You will need to pair again to send files.") },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFDC2626), contentColor = Color.White),
                    onClick = {
                        confirmUnpairPeer = null
                        scope.launch {
                            QuickTransferBridge.forgetPeer(unpairTarget.deviceId)
                            if (selectedPeer?.deviceId == unpairTarget.deviceId) {
                                selectedPeer = null
                            }
                            setStatus("Removed ${unpairTarget.displayName}")
                            refreshPeers()
                        }
                    },
                ) { Text("Unpair") }
            },
            dismissButton = {
                TextButton(onClick = { confirmUnpairPeer = null }) { Text("Cancel") }
            },
        )
    }

    // Target Peer Picker for Files Tab Send (when > 1 paired device)
    if (pendingSendPaths.isNotEmpty()) {
        AlertDialog(
            onDismissRequest = { pendingSendPaths = emptyList() },
            shape = RoundedCornerShape(24.dp),
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("Send ${pendingSendPaths.size} item(s) to…", fontWeight = FontWeight.Bold, color = tokens.text) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    peers.forEach { p ->
                        val isOn = peerOnlineMap[p.deviceId] == true
                        Surface(
                            shape = RoundedCornerShape(16.dp),
                            color = tokens.windowBg.copy(alpha = 0.55f),
                            contentColor = tokens.text,
                            border = BorderStroke(1.dp, cardBorderColor),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(16.dp))
                                .clickable {
                                    val paths = pendingSendPaths
                                    pendingSendPaths = emptyList()
                                    sendPathsToPeer(p, paths)
                                },
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(9.dp)
                                        .clip(CircleShape)
                                        .background(if (isOn) Color(0xFF14B87A) else tokens.muted.copy(alpha = 0.5f)),
                                )
                                Column(Modifier.weight(1f)) {
                                    Text(p.displayName, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                                    Text("${p.platform} · ${if (isOn) "Online" else "Offline"}", fontSize = 11.sp, color = tokens.muted)
                                }
                                Icon(Icons.Default.Send, contentDescription = null, tint = tokens.accent, modifier = Modifier.size(16.dp))
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { pendingSendPaths = emptyList() }) { Text("Cancel") }
            },
        )
    }

    // Signing-key mismatch or package install error explanation dialog
    installErrorDialog?.let { errMsg ->
        AlertDialog(
            onDismissRequest = { installErrorDialog = null },
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("Update Couldn't Install", fontWeight = FontWeight.Bold, color = tokens.text) },
            text = { Text(errMsg, style = MaterialTheme.typography.bodySmall, color = tokens.text) },
            confirmButton = {
                Button(
                    shape = RoundedCornerShape(999.dp),
                    onClick = {
                        installErrorDialog = null
                        runCatching {
                            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
                                data = Uri.parse("package:${activity.packageName}")
                            }
                            activity.startActivity(intent)
                        }
                    },
                ) { Text("App Info") }
            },
            dismissButton = {
                TextButton(onClick = { installErrorDialog = null }) { Text("Close") }
            },
        )
    }

    // Transfers History & Active Queue Modal
    if (showTransfers) {
        TransfersDialog(
            tokens = tokens,
            borderColor = cardBorderColor,
            liveTransfers = activeTransfers,
            jobs = transferJobs,
            onCancelLive = { jobId ->
                scope.launch {
                    QuickTransferBridge.cancelTransfer(jobId)
                    Toast.makeText(activity, "Transfer paused — chunks saved for resume.", Toast.LENGTH_SHORT).show()
                }
            },
            onDismiss = { showTransfers = false },
        )
    }

    // First-run Permissions Onboarding Wizard
    if (showOnboarding) {
        PermissionsOnboardingDialog(
            tokens = tokens,
            borderColor = cardBorderColor,
            hasAllFilesAccess = hasAllFilesAccess,
            hasNotifPerm = hasNotifPerm,
            batteryUnrestricted = batteryUnrestricted,
            onRequestAllFiles = {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    runCatching {
                        val intent = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION).apply {
                            data = Uri.parse("package:${activity.packageName}")
                        }
                        activity.startActivity(intent)
                    }
                }
            },
            onRequestNotif = {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                }
            },
            onRequestBattery = {
                runCatching {
                    val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                        data = Uri.parse("package:${activity.packageName}")
                    }
                    activity.startActivity(intent)
                }
            },
            onDone = {
                showOnboarding = false
                QuickTransferThemes.setOnboardingDone(activity, true)
            },
        )
    }

    // Hardware / gesture Back support for Chat and secondary tabs (FilesTab owns its own BackHandler)
    BackHandler(enabled = selectedPeer != null || tab == 2 || tab == 3) {
        if (selectedPeer != null) {
            selectedPeer = null
            refreshPeers()
        } else {
            tab = 0
            refreshPeers()
        }
    }

    CompositionLocalProvider(LocalContentColor provides tokens.text) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(bgBrush),
    ) {
        if (themeMaterial == ThemeMaterial.LIVE_RAYS) {
            ParticleRaysBackdrop(
                bgColor = tokens.windowBg,
                rayColor = tokens.accent,
                dustColor = tokens.nebulaA.copy(alpha = 1f),
                isLightMode = !isDark,
                particleCount = particleCount,
                modifier = Modifier.fillMaxSize(),
            )
        }
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .imePadding()
                .padding(horizontal = 16.dp, vertical = 12.dp)
                .then(if (selectedPeer != null) Modifier.navigationBarsPadding() else Modifier),
        ) {
            val peer = selectedPeer
            if (peer != null) {
                val isOnline = peerOnlineMap[peer.deviceId] == true
                val latencyMs = peerLatencyMap[peer.deviceId]
                val peerTransfers = activeTransfers.filter { it.peerId == peer.deviceId }

                // Active Chat Thread
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp),
                ) {
                    IconButton(onClick = { selectedPeer = null; refreshPeers() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                    }
                    Column(Modifier.weight(1f)) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(7.dp),
                        ) {
                            Text(peer.displayName, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                            Box(
                                modifier = Modifier
                                    .size(8.dp)
                                    .clip(CircleShape)
                                    .background(if (isOnline) Color(0xFF14B87A) else Color(0xFFF59E0B)),
                            )
                        }
                        Text(
                            if (isOnline) {
                                "${peer.platform} · Online${if (latencyMs != null) " · ${latencyMs} ms" else ""} · TLS 1.3"
                            } else {
                                "${peer.platform} · Offline · Messages queue automatically"
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = if (isOnline) Color(0xFF14B87A) else tokens.muted,
                        )
                    }
                    IconButton(onClick = { refreshMessages(peer.deviceId) }) {
                        Icon(Icons.Default.Refresh, contentDescription = "Refresh")
                    }
                    IconButton(onClick = { confirmUnpairPeer = peer }) {
                        Icon(Icons.Default.DeleteOutline, contentDescription = "Unpair")
                    }
                }

                // Live animated transfer speed / progress strip
                AnimatedVisibility(
                    visible = peerTransfers.isNotEmpty(),
                    enter = fadeIn(tween(180)) + slideInVertically { -it / 2 },
                    exit = fadeOut(tween(180)),
                ) {
                    Column(
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp),
                    ) {
                        peerTransfers.forEach { t ->
                            val rawFrac = if (t.totalBytes > 0L) (t.bytesDone.toFloat() / t.totalBytes.toFloat()).coerceIn(0f, 1f) else 1f
                            val animFrac by animateFloatAsState(
                                targetValue = rawFrac,
                                animationSpec = tween(durationMillis = 180),
                                label = "txProgress",
                            )
                            val pct = (rawFrac * 100f).toInt()
                            val speedTxt = if (!t.done && t.bytesPerSec > 0) " · ${FileActions.formatSpeed(t.bytesPerSec)}" else ""
                            val etaTxt = if (!t.done && t.etaSecs > 0) " · ${t.etaSecs}s left" else ""
                            Surface(
                                shape = RoundedCornerShape(20.dp),
                                color = MaterialTheme.colorScheme.surface,
                                border = BorderStroke(1.dp, tokens.accent.copy(alpha = 0.55f)),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Surface(
                                            shape = RoundedCornerShape(999.dp),
                                            color = (if (t.done) Color(0xFF14B87A) else tokens.accent).copy(alpha = 0.2f),
                                        ) {
                                            Text(
                                                if (t.done) (if (t.direction == "send") "SENT" else "RECEIVED")
                                                else (if (t.direction == "send") "SENDING" else "RECEIVING"),
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.Bold,
                                                color = if (t.done) Color(0xFF14B87A) else tokens.accent,
                                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                                            )
                                        }
                                        Text(t.filename, fontWeight = FontWeight.SemiBold, fontSize = 12.sp, maxLines = 1, modifier = Modifier.weight(1f))
                                        Text("$pct%", fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = tokens.accent)
                                        if (!t.done && t.direction == "send") {
                                            IconButton(
                                                modifier = Modifier.size(24.dp),
                                                onClick = {
                                                    scope.launch {
                                                        QuickTransferBridge.cancelTransfer(t.jobId)
                                                        Toast.makeText(activity, "Transfer paused — chunks saved for resume.", Toast.LENGTH_SHORT).show()
                                                    }
                                                },
                                            ) {
                                                Icon(Icons.Default.Close, contentDescription = "Pause", modifier = Modifier.size(16.dp))
                                            }
                                        }
                                    }
                                    LinearProgressIndicator(
                                        progress = { animFrac },
                                        color = if (t.done) Color(0xFF14B87A) else tokens.accent,
                                        trackColor = cardBorderColor,
                                        modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(999.dp)),
                                    )
                                    Text(
                                        "${FileActions.formatBytes(t.bytesDone)} / ${FileActions.formatBytes(t.totalBytes)}$speedTxt$etaTxt",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = tokens.muted,
                                    )
                                }
                            }
                        }
                    }
                }

                LazyColumn(
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(messages, key = { it.msgId }) { m ->
                        val isSelf = m.direction == "send"
                        val dirLabel = if (isSelf) "Sent" else "Received"
                        val timeText = FileActions.formatClock(m.createdAt)
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = if (isSelf) Arrangement.End else Arrangement.Start,
                        ) {
                            Surface(
                                shape = RoundedCornerShape(16.dp),
                                color = if (isSelf) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
                                contentColor = if (isSelf) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                                border = if (isSelf) null else glassBorder,
                                modifier = Modifier.widthIn(max = 310.dp),
                            ) {
                                Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Text(
                                            dirLabel.uppercase(Locale.US),
                                            fontSize = 9.5.sp,
                                            fontWeight = FontWeight.Bold,
                                            letterSpacing = 0.6.sp,
                                            color = (if (isSelf) MaterialTheme.colorScheme.onPrimary else tokens.accent).copy(alpha = 0.85f),
                                        )
                                        Text(
                                            "$timeText${if (timeText.isNotEmpty()) " · " else ""}${m.deliveryStatus}",
                                            fontSize = 10.sp,
                                            color = (if (isSelf) MaterialTheme.colorScheme.onPrimary else tokens.muted).copy(alpha = 0.78f),
                                        )
                                    }
                                    val imgPath = m.accessiblePath
                                    if (m.kind == "image" && imgPath != null) {
                                        val thumb by produceState<Bitmap?>(initialValue = null, key1 = imgPath) {
                                            value = FileActions.loadThumbnail(imgPath)
                                        }
                                        val bmp = thumb
                                        if (bmp != null) {
                                            Image(
                                                bitmap = bmp.asImageBitmap(),
                                                contentDescription = m.filename ?: "Image preview",
                                                contentScale = ContentScale.Crop,
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .heightIn(max = 220.dp)
                                                    .clip(RoundedCornerShape(10.dp))
                                                    .clickable {
                                                        val err = FileActions.openFile(activity, imgPath, m.filename ?: "image.jpg")
                                                        if (err != null) Toast.makeText(activity, err, Toast.LENGTH_LONG).show()
                                                    },
                                            )
                                        }
                                    }
                                    Text(m.filename ?: m.body, fontWeight = if (m.filename != null) FontWeight.SemiBold else FontWeight.Normal)
                                    if (m.totalBytes != null) {
                                        Text(
                                            FileActions.formatBytes(m.totalBytes),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = (if (isSelf) MaterialTheme.colorScheme.onPrimary else tokens.muted).copy(alpha = 0.8f),
                                        )
                                    }
                                    if (!isSelf && m.filename != null && m.accessiblePath != null) {
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                            TextButton(
                                                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp),
                                                onClick = {
                                                    val msg = FileActions.openFile(activity, m.accessiblePath, m.filename)
                                                    if (msg != null) Toast.makeText(activity, msg, Toast.LENGTH_LONG).show()
                                                },
                                            ) {
                                                Text("Open")
                                            }
                                            TextButton(
                                                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp),
                                                onClick = {
                                                    scope.launch {
                                                        val catRaw = QuickTransferBridge.categoryFolder(m.filename)
                                                        val category = runCatching {
                                                            JSONObject(catRaw).optString("data", "Other").ifBlank { "Other" }
                                                        }.getOrDefault("Other")
                                                        val saved = FileActions.saveToPublicDownloads(
                                                            context = activity,
                                                            sourcePath = m.accessiblePath,
                                                            category = category,
                                                            filename = m.filename,
                                                        )
                                                        val feedback = saved.getOrElse { it.message ?: "Could not save file" }
                                                        setStatus(feedback, error = saved.isFailure)
                                                        Toast.makeText(activity, feedback, Toast.LENGTH_LONG).show()
                                                    }
                                                },
                                            ) {
                                                Text("Save to Downloads")
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                Spacer(Modifier.height(8.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    IconButton(onClick = { filePicker.launch(arrayOf("*/*")) }) {
                        Icon(Icons.Default.AttachFile, contentDescription = "Send file")
                    }
                    IconButton(onClick = {
                        scope.launch {
                            when (val payload = FileActions.readClipboardPayload(activity)) {
                                is ClipboardPayload.Uris -> {
                                    BackgroundTransferManager.sendUris(
                                        context = activity,
                                        peerId = peer.deviceId,
                                        peerName = peer.displayName,
                                        uris = payload.uris,
                                        hasAllFilesAccess = hasAllFilesAccess,
                                        onFinished = { _, _ -> refreshMessages(peer.deviceId) },
                                    )
                                }
                                is ClipboardPayload.Text -> {
                                    val res = QuickTransferBridge.sendClipboardText(peer.deviceId, payload.text)
                                    val ok = runCatching { JSONObject(res).optBoolean("ok") }.getOrDefault(false)
                                    Toast.makeText(
                                        activity,
                                        if (ok) "Clipboard sent to ${peer.displayName}!" else "Could not send clipboard.",
                                        Toast.LENGTH_SHORT,
                                    ).show()
                                }
                                ClipboardPayload.Empty -> {
                                    Toast.makeText(
                                        activity,
                                        "Clipboard is empty — copy text/screenshot or long-press Message to paste.",
                                        Toast.LENGTH_SHORT,
                                    ).show()
                                }
                            }
                        }
                    }) {
                        Icon(Icons.Default.ContentPaste, contentDescription = "Send clipboard")
                    }
                    val receiveContentListener = remember(peer.deviceId, hasAllFilesAccess) {
                        object : ReceiveContentListener {
                            override fun onReceive(transferableContent: TransferableContent): TransferableContent? {
                                if (!transferableContent.hasMediaType(MediaType.Image) &&
                                    !transferableContent.hasMediaType(MediaType.All)
                                ) {
                                    return transferableContent
                                }
                                val pastedUris = mutableListOf<Uri>()
                                val remaining = transferableContent.consume { item ->
                                    val u = item.uri
                                    if (u != null) {
                                        pastedUris.add(u)
                                        true
                                    } else {
                                        false
                                    }
                                }
                                if (pastedUris.isNotEmpty()) {
                                    BackgroundTransferManager.sendUris(
                                        context = activity,
                                        peerId = peer.deviceId,
                                        peerName = peer.displayName,
                                        uris = pastedUris,
                                        hasAllFilesAccess = hasAllFilesAccess,
                                        onFinished = { _, _ -> refreshMessages(peer.deviceId) },
                                    )
                                }
                                return remaining
                            }
                        }
                    }
                    Surface(
                        shape = RoundedCornerShape(999.dp),
                        color = tokens.windowBg.copy(alpha = 0.55f),
                        border = BorderStroke(1.dp, cardBorderColor),
                        modifier = Modifier.weight(1f),
                    ) {
                        BasicTextField(
                            state = msgFieldState,
                            lineLimits = TextFieldLineLimits.SingleLine,
                            textStyle = TextStyle(color = tokens.text, fontSize = 15.sp),
                            cursorBrush = SolidColor(tokens.accent),
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 12.dp)
                                .contentReceiver(receiveContentListener),
                            decorator = { innerTextField ->
                                Box(contentAlignment = Alignment.CenterStart) {
                                    if (msgFieldState.text.isEmpty()) {
                                        Text("Message…", color = tokens.muted, fontSize = 15.sp)
                                    }
                                    innerTextField()
                                }
                            },
                        )
                    }
                    Button(
                        shape = RoundedCornerShape(999.dp),
                        onClick = {
                            val text = msgFieldState.text.toString().trim()
                            if (text.isNotEmpty()) {
                                msgFieldState.clearText()
                                scope.launch {
                                    QuickTransferBridge.sendMessage(peer.deviceId, text)
                                    refreshMessages(peer.deviceId)
                                }
                            }
                        },
                    ) { Text("Send") }
                }
            } else {
                // Persistent Update Banner (reflects background Download / Ready-to-Install / Retry)
                val dlNow = downloadState
                val updBanner = when (dlNow) {
                    is UpdateDownloadState.Ready -> dlNow.info
                    is UpdateDownloadState.Downloading -> dlNow.info
                    is UpdateDownloadState.Failed -> dlNow.info
                    UpdateDownloadState.Idle -> availableUpdate
                }
                if (updBanner != null && tab != 3) {
                    val isReady = dlNow is UpdateDownloadState.Ready && dlNow.info.versionCode == updBanner.versionCode
                    val isDl = dlNow is UpdateDownloadState.Downloading && dlNow.info.versionCode == updBanner.versionCode
                    val dlFrac = if (dlNow is UpdateDownloadState.Downloading) dlNow.progress else 0f
                    Surface(
                        shape = RoundedCornerShape(22.dp),
                        color = tokens.accent.copy(alpha = 0.16f),
                        contentColor = tokens.text,
                        border = BorderStroke(1.dp, tokens.accent.copy(alpha = 0.55f)),
                        modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp),
                    ) {
                        Column(Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        when {
                                            isReady -> "Ready to install v${updBanner.versionName}"
                                            isDl -> "Downloading v${updBanner.versionName} (${(dlFrac * 100).toInt()}%)"
                                            else -> "Update available: v${updBanner.versionName}"
                                        },
                                        fontWeight = FontWeight.SemiBold,
                                        fontSize = 13.sp,
                                        color = tokens.text,
                                    )
                                    Text(
                                        when {
                                            isReady -> "Downloaded & verified — tap Install anytime"
                                            isDl -> "Runs safely in background even if minimized"
                                            dlNow is UpdateDownloadState.Failed -> dlNow.message
                                            else -> updBanner.notes.ifBlank { "Tap to download in background" }
                                        },
                                        style = MaterialTheme.typography.bodySmall,
                                        color = tokens.muted,
                                        maxLines = 1,
                                    )
                                }
                                Button(
                                    shape = RoundedCornerShape(999.dp),
                                    enabled = !isDl,
                                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                                    onClick = {
                                        if (dlNow is UpdateDownloadState.Ready && dlNow.info.versionCode == updBanner.versionCode) {
                                            UpdateChecker.launchInstaller(activity, dlNow.info, dlNow.apkFile)
                                                .onSuccess { setStatus(it) }
                                                .onFailure {
                                                    val msg = it.message ?: "Could not open installer"
                                                    setStatus(msg.lineSequence().firstOrNull() ?: msg, error = true)
                                                    installErrorDialog = msg
                                                }
                                        } else {
                                            UpdateDownloadManager.startOrResume(activity, updBanner, autoOpenInstaller = true)
                                        }
                                    },
                                ) {
                                    Text(
                                        when {
                                            isReady -> "Install"
                                            isDl -> "${(dlFrac * 100).toInt()}%"
                                            dlNow is UpdateDownloadState.Failed -> "Resume"
                                            else -> "Update"
                                        },
                                    )
                                }
                            }
                            if (isDl) {
                                LinearProgressIndicator(
                                    progress = { dlFrac },
                                    color = tokens.accent,
                                    trackColor = cardBorderColor,
                                    modifier = Modifier.fillMaxWidth().height(5.dp).clip(RoundedCornerShape(999.dp)),
                                )
                            }
                        }
                    }
                }

                if (statusText.isNotBlank() && tab != 1) {
                    Surface(
                        shape = RoundedCornerShape(999.dp),
                        color = if (isErrorBanner) Color(0x33F87171) else MaterialTheme.colorScheme.surface,
                        contentColor = if (isErrorBanner) Color(0xFFFCA5A5) else tokens.text,
                        border = BorderStroke(
                            1.dp,
                            if (isErrorBanner) Color(0xAAF87171) else cardBorderColor,
                        ),
                        modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                    ) {
                        Text(
                            statusText,
                            style = MaterialTheme.typography.bodySmall,
                            color = if (isErrorBanner) Color(0xFFFCA5A5) else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.85f),
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 9.dp),
                        )
                    }
                }

                when (tab) {
                    0 -> {
                        val liveCount = activeTransfers.count { !it.done }
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("QuickTransfer", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
                            OutlinedButton(
                                shape = RoundedCornerShape(999.dp),
                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                                border = BorderStroke(1.dp, if (liveCount > 0) tokens.accent else cardBorderColor),
                                onClick = {
                                    refreshJobs()
                                    showTransfers = true
                                },
                            ) {
                                Icon(Icons.Default.History, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(if (liveCount > 0) "Transfers ($liveCount)" else "Transfers", fontSize = 12.sp)
                            }
                        }
                        Spacer(Modifier.height(10.dp))
                        if (pendingSharedUris.isNotEmpty()) {
                            Surface(
                                shape = RoundedCornerShape(20.dp),
                                color = tokens.accent.copy(alpha = 0.16f),
                                contentColor = tokens.text,
                                border = BorderStroke(1.dp, tokens.accent.copy(alpha = 0.55f)),
                                modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp),
                            ) {
                                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Text(
                                        "Ready to send ${pendingSharedUris.size} shared file(s) — tap a device below.",
                                        fontSize = 12.5.sp,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        if (peers.size == 1) {
                                            Button(
                                                shape = RoundedCornerShape(999.dp),
                                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                                                onClick = {
                                                    val target = peers.first()
                                                    val uris = pendingSharedUris
                                                    onConsumeSharedUris()
                                                    selectedPeer = target
                                                    sendUrisToPeer(target, uris)
                                                },
                                            ) { Text("Send to ${peers.first().displayName}", fontSize = 12.sp) }
                                        }
                                        TextButton(
                                            shape = RoundedCornerShape(999.dp),
                                            onClick = {
                                                onConsumeSharedUris()
                                                setStatus("Shared files cleared.")
                                            },
                                        ) { Text("Cancel", fontSize = 12.sp) }
                                    }
                                }
                            }
                        }
                        if (peers.isEmpty()) {
                            Box(Modifier.weight(1f).fillMaxWidth().padding(bottom = 86.dp), contentAlignment = Alignment.Center) {
                                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                    Text("No paired devices yet", style = MaterialTheme.typography.titleMedium)
                                    Text(
                                        "Connect both devices to the same Wi-Fi or hotspot, then tap Connect.",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f),
                                    )
                                    Button(
                                        shape = RoundedCornerShape(999.dp),
                                        onClick = { tab = 2; refreshDiscovered(); refreshLocalIps() },
                                    ) {
                                        Icon(Icons.Default.QrCodeScanner, contentDescription = null, modifier = Modifier.size(18.dp))
                                        Spacer(Modifier.width(8.dp))
                                        Text("Connect a Device")
                                    }
                                }
                            }
                        } else {
                            LazyColumn(
                                contentPadding = PaddingValues(bottom = 96.dp),
                                verticalArrangement = Arrangement.spacedBy(9.dp),
                            ) {
                                items(peers, key = { it.deviceId }) { p ->
                                    val isOn = peerOnlineMap[p.deviceId] == true
                                    val lat = peerLatencyMap[p.deviceId]
                                    Surface(
                                        shape = RoundedCornerShape(22.dp),
                                        color = MaterialTheme.colorScheme.surface,
                                        border = glassBorder,
                                        shadowElevation = 2.dp,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(22.dp))
                                            .clickable {
                                                selectedPeer = p
                                                refreshMessages(p.deviceId)
                                                if (pendingSharedUris.isNotEmpty()) {
                                                    val uris = pendingSharedUris
                                                    onConsumeSharedUris()
                                                    sendUrisToPeer(p, uris)
                                                }
                                            },
                                    ) {
                                        Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                            Box(
                                                modifier = Modifier
                                                    .size(10.dp)
                                                    .clip(CircleShape)
                                                    .background(if (isOn) Color(0xFF14B87A) else tokens.muted.copy(alpha = 0.45f)),
                                            )
                                            Spacer(Modifier.width(12.dp))
                                            Column(Modifier.weight(1f)) {
                                                Text(p.displayName, fontWeight = FontWeight.SemiBold)
                                                Text(
                                                    "${p.platform} · ${if (isOn) "Online${if (lat != null) " (${lat} ms)" else ""}" else "Offline"} · ${p.lastIp.ifBlank { "Wi-Fi" }}:${p.lastPort}",
                                                    style = MaterialTheme.typography.bodySmall,
                                                    color = if (isOn) Color(0xFF14B87A) else tokens.muted,
                                                )
                                            }
                                            Icon(Icons.Default.ChevronRight, contentDescription = null)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    1 -> {
                        FilesTab(
                            activity = activity,
                            vaultDir = vaultDir,
                            hasAllFilesAccess = hasAllFilesAccess,
                            peers = peers,
                            tokens = tokens,
                            borderColor = cardBorderColor,
                            onSendPaths = { paths ->
                                if (peers.size == 1) {
                                    sendPathsToPeer(peers.first(), paths)
                                } else if (peers.size > 1) {
                                    pendingSendPaths = paths
                                }
                            },
                            onBackAtRoot = {
                                tab = 0
                                refreshPeers()
                            },
                        )
                    }

                    2 -> {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .verticalScroll(rememberScrollState())
                                .padding(bottom = 96.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Text("Connect Device", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)

                            // 1. Primary 1-Tap Action: In-App QR Scanner
                            Button(
                                onClick = { startQrScan() },
                                modifier = Modifier.fillMaxWidth().height(52.dp),
                                shape = RoundedCornerShape(999.dp),
                            ) {
                                Icon(Icons.Default.QrCodeScanner, contentDescription = null)
                                Spacer(Modifier.width(8.dp))
                                Text("Scan QR Code on PC", fontWeight = FontWeight.SemiBold)
                            }

                            // 2. Nearby Devices (Auto-discovery + Hotspot Sweep)
                            Surface(
                                shape = RoundedCornerShape(22.dp),
                                color = MaterialTheme.colorScheme.surface,
                                border = glassBorder,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Text("Nearby on Wi-Fi / Hotspot", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                                            Text("Tap a device to send a 1-tap connect request", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
                                        }
                                        OutlinedButton(
                                            shape = RoundedCornerShape(999.dp),
                                            enabled = !isScanning,
                                            onClick = {
                                                scope.launch {
                                                    isScanning = true
                                                    discovered = emptyList()
                                                    setStatus("Scanning Wi-Fi / hotspot subnet…")
                                                    val raw = QuickTransferBridge.scanNetwork()
                                                    val fresh = runCatching {
                                                        val obj = JSONObject(raw)
                                                        if (!obj.optBoolean("ok")) emptyList()
                                                        else {
                                                            val arr = obj.optJSONArray("data") ?: JSONArray()
                                                            buildList {
                                                                for (i in 0 until arr.length()) {
                                                                    val p = arr.getJSONObject(i)
                                                                    add(
                                                                        DiscoveredItem(
                                                                            deviceId = p.getString("device_id"),
                                                                            displayName = p.getString("display_name"),
                                                                            platform = p.optString("platform", "other"),
                                                                            certSha256 = p.optString("cert_sha256", ""),
                                                                            ip = p.optString("ip", ""),
                                                                            port = p.optInt("port", 53318),
                                                                            source = p.optString("source", "scan"),
                                                                        ),
                                                                    )
                                                                }
                                                            }
                                                        }
                                                    }.getOrDefault(emptyList())
                                                    discovered = fresh
                                                    val pairedSet = peers.map { it.deviceId }.toSet()
                                                    val newCount = fresh.count { it.deviceId !in pairedSet }
                                                    isScanning = false
                                                    setStatus(
                                                        when {
                                                            newCount > 0 -> "Found $newCount new live device(s) on your network!"
                                                            fresh.isNotEmpty() -> "All ${fresh.size} live device(s) are already in your Devices tab."
                                                            else -> "No devices found right now. Make sure both devices are on the same Wi-Fi or hotspot."
                                                        },
                                                    )
                                                }
                                            },
                                        ) {
                                            Text(if (isScanning) "Scanning…" else "Scan")
                                        }
                                    }

                                    val pairedIds = remember(peers) { peers.map { it.deviceId }.toSet() }
                                    val newDiscovered = remember(discovered, pairedIds) {
                                        discovered.filter { it.deviceId !in pairedIds }
                                    }
                                    if (newDiscovered.isEmpty()) {
                                        Text(
                                            if (discovered.isNotEmpty()) {
                                                "All nearby devices are already in your Devices tab."
                                            } else {
                                                "Looking for QuickTransfer devices nearby…\nKeep both devices on the same Wi-Fi or hotspot."
                                            },
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f),
                                        )
                                    } else {
                                        newDiscovered.forEach { d ->
                                            Surface(
                                                shape = RoundedCornerShape(18.dp),
                                                color = MaterialTheme.colorScheme.background.copy(alpha = 0.45f),
                                                border = glassBorder,
                                                modifier = Modifier.fillMaxWidth().clickable {
                                                    scope.launch {
                                                        val addr = "${d.ip}:${d.port}"
                                                        setStatus("Requesting pairing with ${d.displayName}…")
                                                        val res = QuickTransferBridge.requestPair(addr, d.certSha256)
                                                        val obj = runCatching { JSONObject(res) }.getOrNull()
                                                        if (obj?.optBoolean("ok") == true) {
                                                            val data = obj.getJSONObject("data")
                                                            outgoingPair = OutgoingPairItem(
                                                                peerName = d.displayName,
                                                                addr = data.getString("addr"),
                                                                pinnedFp = data.getString("pinned_fp"),
                                                                requestId = data.getString("request_id"),
                                                                sasCode = data.getString("sas_code"),
                                                            )
                                                        } else {
                                                            setStatus(parseError(res, "Could not reach ${d.displayName}"), error = true)
                                                        }
                                                    }
                                                },
                                            ) {
                                                Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                                                    Icon(
                                                        if (d.platform == "android") Icons.Default.Smartphone else Icons.Default.Laptop,
                                                        contentDescription = null,
                                                        tint = MaterialTheme.colorScheme.primary,
                                                    )
                                                    Spacer(Modifier.width(10.dp))
                                                    Column(Modifier.weight(1f)) {
                                                        Text(d.displayName, fontWeight = FontWeight.SemiBold)
                                                        Text(
                                                            d.platform.replaceFirstChar { it.uppercase() },
                                                            style = MaterialTheme.typography.bodySmall,
                                                            color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f),
                                                        )
                                                    }
                                                    Text("Connect", color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 3. This Phone Info
                            Surface(
                                shape = RoundedCornerShape(22.dp),
                                color = MaterialTheme.colorScheme.surface,
                                border = glassBorder,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Text("This Phone", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                                    Text(
                                        deviceName,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = MaterialTheme.colorScheme.onSurface,
                                    )
                                    Text(
                                        if (localIps.isNotEmpty()) "Visible to nearby devices · Pairing code: $qrPin"
                                        else "Connect to Wi-Fi or hotspot to pair",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f),
                                    )
                                }
                            }

                            // 4. Collapsible Manual Fallback
                            Surface(
                                shape = RoundedCornerShape(22.dp),
                                color = MaterialTheme.colorScheme.surface,
                                border = glassBorder,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        modifier = Modifier.fillMaxWidth().clickable { showFallback = !showFallback },
                                    ) {
                                        Text("Manual IP / Link (Fallback)", fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                                        Icon(
                                            if (showFallback) Icons.Default.ExpandLess else Icons.Default.ExpandMore,
                                            contentDescription = null,
                                        )
                                    }
                                    if (showFallback) {
                                        OutlinedTextField(
                                            value = uriInput,
                                            onValueChange = { uriInput = it },
                                            label = { Text("Paste quicktransfer:// link") },
                                            colors = qtTextFieldColors(tokens),
                                            shape = RoundedCornerShape(999.dp),
                                            modifier = Modifier.fillMaxWidth(),
                                            singleLine = true,
                                        )
                                        OutlinedButton(
                                            shape = RoundedCornerShape(999.dp),
                                            onClick = { pairWithUri(uriInput) },
                                            modifier = Modifier.fillMaxWidth(),
                                        ) { Text("Connect via Link") }

                                        HorizontalDivider()

                                        OutlinedTextField(
                                            value = addrInput,
                                            onValueChange = { addrInput = it },
                                            label = { Text("PC IP:PORT (e.g. 10.222.239.60:53318)") },
                                            colors = qtTextFieldColors(tokens),
                                            shape = RoundedCornerShape(999.dp),
                                            modifier = Modifier.fillMaxWidth(),
                                            singleLine = true,
                                        )
                                        OutlinedTextField(
                                            value = pinInput,
                                            onValueChange = { pinInput = it },
                                            label = { Text("6-digit code shown on PC") },
                                            colors = qtTextFieldColors(tokens),
                                            shape = RoundedCornerShape(999.dp),
                                            modifier = Modifier.fillMaxWidth(),
                                            singleLine = true,
                                        )
                                        Button(
                                            onClick = {
                                                scope.launch {
                                                    setStatus("Connecting to $addrInput…")
                                                    val raw = QuickTransferBridge.pairManual(addrInput, pinInput)
                                                    val obj = runCatching { JSONObject(raw) }.getOrNull()
                                                    if (obj?.optBoolean("ok") == true) {
                                                        setStatus("Connected!")
                                                        pinInput = ""
                                                        refreshPeers()
                                                        tab = 0
                                                    } else {
                                                        setStatus(parseError(raw, "Could not connect. Check IP, PIN, and PC firewall."), error = true)
                                                    }
                                                }
                                            },
                                            modifier = Modifier.fillMaxWidth(),
                                        ) { Text("Connect with IP + Code") }
                                    }
                                }
                            }
                        }
                    }

                    3 -> {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .verticalScroll(rememberScrollState())
                                .padding(bottom = 96.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Text("Settings", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)

                            // Appearance Card (synced palettes across devices)
                            Surface(
                                shape = RoundedCornerShape(16.dp),
                                color = MaterialTheme.colorScheme.surface,
                                border = glassBorder,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Text("Appearance & Theme", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                                            Text(
                                                "${if (isDark) "Dark" else "Light"} · ${themeMaterial.label} · ${QuickTransferThemes.palettes.firstOrNull { it.id == themePalette }?.name ?: "Midnight"}",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = tokens.muted,
                                            )
                                        }
                                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                            OutlinedButton(
                                                onClick = { onSetDark(false) },
                                                border = BorderStroke(1.dp, if (!isDark) tokens.accent else cardBorderColor),
                                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                                            ) { Text("Light", fontSize = 12.sp) }
                                            OutlinedButton(
                                                onClick = { onSetDark(true) },
                                                border = BorderStroke(1.dp, if (isDark) tokens.accent else cardBorderColor),
                                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                                            ) { Text("Dark", fontSize = 12.sp) }
                                        }
                                    }

                                    Text("Background Material", style = MaterialTheme.typography.labelMedium, color = tokens.muted)
                                    ThemeMaterial.entries.chunked(2).forEach { matRow ->
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                                            matRow.forEach { mat ->
                                                val selected = themeMaterial == mat
                                                Surface(
                                                    shape = RoundedCornerShape(18.dp),
                                                    color = if (selected) tokens.accent.copy(alpha = 0.18f) else tokens.windowBg.copy(alpha = 0.55f),
                                                    border = BorderStroke(1.dp, if (selected) tokens.accent else cardBorderColor),
                                                    modifier = Modifier.weight(1f).clickable { onSetMaterial(mat) },
                                                ) {
                                                    Column(Modifier.padding(horizontal = 12.dp, vertical = 10.dp)) {
                                                        Text(mat.label, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                                                        Text(mat.hint, style = MaterialTheme.typography.labelSmall, color = tokens.muted, maxLines = 1)
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    if (themeMaterial == ThemeMaterial.LIVE_RAYS) {
                                        Text("Effect Intensity", style = MaterialTheme.typography.labelMedium, color = tokens.muted)
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                                            listOf(
                                                2500 to "Light",
                                                6000 to "Balanced",
                                                16500 to "Full",
                                            ).forEach { (cnt, lbl) ->
                                                val active = particleCount == cnt
                                                Surface(
                                                    shape = RoundedCornerShape(999.dp),
                                                    color = if (active) tokens.accent.copy(alpha = 0.2f) else tokens.windowBg.copy(alpha = 0.55f),
                                                    border = BorderStroke(1.dp, if (active) tokens.accent else cardBorderColor),
                                                    modifier = Modifier.weight(1f).clickable { onSetParticleCount(cnt) },
                                                ) {
                                                    Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(vertical = 8.dp)) {
                                                        Text(lbl, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Text("Color Palette", style = MaterialTheme.typography.labelMedium, color = tokens.muted)
                                    QuickTransferThemes.palettes.chunked(3).forEach { rowItems ->
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                                            rowItems.forEach { pal ->
                                                val sw = if (isDark) pal.dark else pal.light
                                                val selected = themePalette == pal.id
                                                Surface(
                                                    shape = RoundedCornerShape(999.dp),
                                                    color = if (selected) tokens.accent.copy(alpha = 0.18f) else tokens.windowBg.copy(alpha = 0.55f),
                                                    border = BorderStroke(1.dp, if (selected) tokens.accent else cardBorderColor),
                                                    modifier = Modifier.weight(1f).clickable { onSetPalette(pal.id) },
                                                ) {
                                                    Row(
                                                        modifier = Modifier.padding(horizontal = 9.dp, vertical = 9.dp),
                                                        verticalAlignment = Alignment.CenterVertically,
                                                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                                                    ) {
                                                        Box(
                                                            modifier = Modifier
                                                                .size(18.dp)
                                                                .clip(CircleShape)
                                                                .background(sw.accent)
                                                                .border(1.dp, Color.White.copy(alpha = 0.35f), CircleShape),
                                                        )
                                                        Text(pal.name, fontSize = 12.sp, fontWeight = FontWeight.Medium, maxLines = 1)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                    Text("Duplicate File Handling", fontWeight = FontWeight.SemiBold)
                                    Text(
                                        "Choose what happens when sending a file whose name already exists on the receiver.",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = tokens.muted,
                                    )
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                                        listOf(
                                            "auto_rename" to "Auto-rename",
                                            "skip" to "Skip",
                                            "overwrite" to "Overwrite",
                                        ).forEach { (id, label) ->
                                            val active = conflictPolicy == id
                                            Surface(
                                                shape = RoundedCornerShape(999.dp),
                                                color = if (active) tokens.accent.copy(alpha = 0.18f) else tokens.windowBg.copy(alpha = 0.55f),
                                                border = BorderStroke(1.dp, if (active) tokens.accent else cardBorderColor),
                                                modifier = Modifier.weight(1f).clickable {
                                                    conflictPolicy = id
                                                    prefs.edit().putString("conflict_policy", id).apply()
                                                    scope.launch { QuickTransferBridge.setConflictPolicy(id) }
                                                },
                                            ) {
                                                Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(vertical = 10.dp)) {
                                                    Text(label, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                                Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                    Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                            ) {
                                                Text("All Files Access", fontWeight = FontWeight.SemiBold)
                                                if (hasAllFilesAccess) {
                                                    Surface(
                                                        shape = RoundedCornerShape(999.dp),
                                                        color = Color(0xFF14B87A).copy(alpha = 0.2f),
                                                    ) {
                                                        Text(
                                                            "Granted",
                                                            fontSize = 10.sp,
                                                            fontWeight = FontWeight.Bold,
                                                            color = Color(0xFF14B87A),
                                                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp),
                                                        )
                                                    }
                                                }
                                            }
                                            Text(
                                                if (hasAllFilesAccess) "Enabled — saving sorted into Downloads/QuickTransfer/<Format>."
                                                else "Recommended for fast browsing & saving anywhere.",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = tokens.muted,
                                            )
                                        }
                                        if (!hasAllFilesAccess) {
                                            OutlinedButton(onClick = {
                                                val intent = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION).apply {
                                                    data = Uri.parse("package:${activity.packageName}")
                                                }
                                                activity.startActivity(intent)
                                            }) { Text("Allow") }
                                        } else {
                                            Icon(Icons.Default.CheckCircle, contentDescription = "Granted", tint = Color(0xFF14B87A))
                                        }
                                    }
                                }
                            }
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                                Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                    Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Text("Notifications", fontWeight = FontWeight.SemiBold)
                                            Text(
                                                if (hasNotifPerm) "Enabled — background transfer alerts active."
                                                else "Shows transfer progress when screen locks.",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = tokens.muted,
                                            )
                                        }
                                        if (hasNotifPerm) {
                                            Icon(Icons.Default.CheckCircle, contentDescription = "Granted", tint = Color(0xFF14B87A))
                                        } else {
                                            OutlinedButton(onClick = { notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS) }) { Text("Allow") }
                                        }
                                    }
                                }
                            }

                            Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text("Background Battery", fontWeight = FontWeight.SemiBold)
                                        Text(
                                            if (batteryUnrestricted) "Unrestricted — large transfers stay alive."
                                            else "Allow unrestricted battery so large transfers never stop.",
                                            style = MaterialTheme.typography.bodySmall,
                                            color = tokens.muted,
                                        )
                                    }
                                    if (batteryUnrestricted) {
                                        Icon(Icons.Default.CheckCircle, contentDescription = "Unrestricted", tint = Color(0xFF14B87A))
                                    } else {
                                        OutlinedButton(onClick = {
                                            runCatching {
                                                val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                                                    data = Uri.parse("package:${activity.packageName}")
                                                }
                                                activity.startActivity(intent)
                                            }
                                        }) { Text("Allow") }
                                    }
                                }
                            }

                            Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                    val dl = downloadState
                                    val isDl = dl is UpdateDownloadState.Downloading
                                    val upd = when (dl) {
                                        is UpdateDownloadState.Ready -> dl.info
                                        is UpdateDownloadState.Downloading -> dl.info
                                        is UpdateDownloadState.Failed -> dl.info
                                        UpdateDownloadState.Idle -> availableUpdate
                                    }
                                    val isReady = dl is UpdateDownloadState.Ready && upd != null && dl.info.versionCode == upd.versionCode
                                    val dlProgress = if (dl is UpdateDownloadState.Downloading) dl.progress else 0f
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                            ) {
                                                Text("App Updates", fontWeight = FontWeight.SemiBold, color = tokens.text)
                                                Surface(
                                                    shape = RoundedCornerShape(999.dp),
                                                    color = tokens.accent.copy(alpha = 0.16f),
                                                ) {
                                                    Text(
                                                        "v$appVersionName · #$appVersionCode",
                                                        fontSize = 10.sp,
                                                        fontWeight = FontWeight.SemiBold,
                                                        fontFamily = FontFamily.Monospace,
                                                        color = tokens.accent,
                                                        modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
                                                    )
                                                }
                                            }
                                            Text(
                                                when {
                                                    isReady -> "v${upd!!.versionName} downloaded & verified — ready to install!"
                                                    isDl -> "Downloading v${upd!!.versionName}… ${(dlProgress * 100).toInt()}% (runs in background)"
                                                    dl is UpdateDownloadState.Failed -> dl.message
                                                    else -> updateStatus
                                                },
                                                style = MaterialTheme.typography.bodySmall,
                                                color = tokens.muted,
                                            )
                                        }
                                        OutlinedButton(
                                            shape = RoundedCornerShape(999.dp),
                                            enabled = !isCheckingUpdate && !isDl,
                                            onClick = {
                                                scope.launch {
                                                    isCheckingUpdate = true
                                                    updateStatus = "Checking for updates…"
                                                    when (val r = UpdateChecker.checkForUpdate(activity)) {
                                                        is UpdateCheckResult.Available -> {
                                                            availableUpdate = r.info
                                                            UpdateDownloadManager.hydrate(activity)
                                                            val after = UpdateDownloadManager.state.value
                                                            updateStatus = if (after is UpdateDownloadState.Ready && after.info.versionCode == r.info.versionCode) {
                                                                "v${r.info.versionName} already downloaded — tap Install!"
                                                            } else {
                                                                "New version v${r.info.versionName} available!"
                                                            }
                                                        }
                                                        is UpdateCheckResult.UpToDate -> {
                                                            availableUpdate = null
                                                            UpdateDownloadManager.hydrate(activity)
                                                            updateStatus = "You're on the latest version (v${r.currentVersionName})."
                                                        }
                                                        is UpdateCheckResult.Failed -> {
                                                            updateStatus = r.message
                                                        }
                                                    }
                                                    isCheckingUpdate = false
                                                }
                                            },
                                        ) { Text(if (isCheckingUpdate) "Checking…" else "Check") }
                                    }
                                    if (upd != null) {
                                        if (upd.notes.isNotBlank()) {
                                            Text(upd.notes, style = MaterialTheme.typography.bodySmall, color = tokens.muted)
                                        }
                                        if (isDl) {
                                            LinearProgressIndicator(
                                                progress = { dlProgress },
                                                color = tokens.accent,
                                                trackColor = cardBorderColor,
                                                modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(999.dp)),
                                            )
                                        }
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                                            Button(
                                                shape = RoundedCornerShape(999.dp),
                                                enabled = !isDl,
                                                modifier = Modifier.weight(1f),
                                                onClick = {
                                                    if (dl is UpdateDownloadState.Ready && dl.info.versionCode == upd.versionCode) {
                                                        UpdateChecker.launchInstaller(activity, dl.info, dl.apkFile)
                                                            .onSuccess { setStatus(it) }
                                                            .onFailure {
                                                                val msg = it.message ?: "Could not open installer"
                                                                setStatus(msg.lineSequence().firstOrNull() ?: msg, error = true)
                                                                installErrorDialog = msg
                                                            }
                                                    } else {
                                                        UpdateDownloadManager.startOrResume(activity, upd, autoOpenInstaller = true)
                                                    }
                                                },
                                            ) {
                                                Text(
                                                    when {
                                                        isReady -> "Install v${upd.versionName}"
                                                        isDl -> "Downloading… ${(dlProgress * 100).toInt()}%"
                                                        dl is UpdateDownloadState.Failed -> "Resume Download v${upd.versionName}"
                                                        else -> "Download & Install v${upd.versionName}"
                                                    },
                                                )
                                            }
                                            if (isReady) {
                                                OutlinedButton(
                                                    shape = RoundedCornerShape(999.dp),
                                                    onClick = {
                                                        UpdateDownloadManager.startOrResume(activity, upd, forceRedownload = true, autoOpenInstaller = true)
                                                    },
                                                ) { Text("Re-fetch", fontSize = 12.sp) }
                                            }
                                        }
                                    }
                                }
                            }

                            Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Text("Troubleshoot Connection", fontWeight = FontWeight.SemiBold)
                                            Text("Check Wi-Fi & port status if devices can't connect.", style = MaterialTheme.typography.bodySmall, color = tokens.muted)
                                        }
                                        OutlinedButton(
                                            shape = RoundedCornerShape(999.dp),
                                            onClick = { showOnboarding = true },
                                        ) { Text("Setup Guide", fontSize = 12.sp) }
                                        Spacer(Modifier.width(6.dp))
                                        OutlinedButton(
                                            shape = RoundedCornerShape(999.dp),
                                            onClick = {
                                                showTrouble = !showTrouble
                                                if (showTrouble) {
                                                    scope.launch { troubleText = QuickTransferBridge.doctor() }
                                                }
                                            },
                                        ) { Text(if (showTrouble) "Hide" else "Check", fontSize = 12.sp) }
                                    }
                                    if (showTrouble && troubleText.isNotEmpty()) {
                                        val parsedChecks = runCatching {
                                            val root = JSONObject(troubleText)
                                            val data = root.optJSONObject("data") ?: root
                                            val arr = data.optJSONArray("checks") ?: JSONArray()
                                            buildList {
                                                for (i in 0 until arr.length()) {
                                                    val item = arr.getJSONObject(i)
                                                    val status = item.optString("status", "pass")
                                                    val name = item.optString("name", "Check")
                                                    val detail = item.optString("hint").ifBlank { item.optString("detail") }
                                                    add(Triple(status, name, detail))
                                                }
                                            }
                                        }.getOrDefault(emptyList())
                                        if (parsedChecks.isEmpty()) {
                                            Text(
                                                "Everything looks ready. Make sure both devices are on the same Wi-Fi or hotspot.",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = tokens.muted,
                                            )
                                        } else {
                                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                                parsedChecks.forEach { (status, name, detail) ->
                                                    val badgeColor = when (status.lowercase(Locale.US)) {
                                                        "pass" -> Color(0xFF14B87A)
                                                        "warn" -> Color(0xFFF59E0B)
                                                        else -> Color(0xFFEF4444)
                                                    }
                                                    val badgeLabel = when (status.lowercase(Locale.US)) {
                                                        "pass" -> "OK"
                                                        "warn" -> "Check"
                                                        else -> "Issue"
                                                    }
                                                    Row(
                                                        verticalAlignment = Alignment.Top,
                                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                                        modifier = Modifier.fillMaxWidth(),
                                                    ) {
                                                        Surface(
                                                            shape = RoundedCornerShape(999.dp),
                                                            color = badgeColor.copy(alpha = 0.18f),
                                                        ) {
                                                            Text(
                                                                badgeLabel,
                                                                fontSize = 10.sp,
                                                                fontWeight = FontWeight.Bold,
                                                                color = badgeColor,
                                                                modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
                                                            )
                                                        }
                                                        Column(Modifier.weight(1f)) {
                                                            Text(name, fontSize = 12.5.sp, fontWeight = FontWeight.Medium, color = tokens.text)
                                                            if (detail.isNotBlank()) {
                                                                Text(detail, style = MaterialTheme.typography.bodySmall, color = tokens.muted)
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Clean consumer App Info card
                            Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Text("App Info", fontWeight = FontWeight.SemiBold, color = tokens.text)
                                    Text("QuickTransfer v$appVersionName (build $appVersionCode)", style = MaterialTheme.typography.bodySmall, color = tokens.text)
                                    Text("Private device-to-device file transfer over local Wi-Fi.", style = MaterialTheme.typography.bodySmall, color = tokens.muted)
                                }
                            }
                        }
                    }
                }
            }
        }

        if (selectedPeer == null) {
            FloatingPillNavBar(
                selectedTab = tab,
                tokens = tokens,
                containerColor = navBgColor,
                borderColor = cardBorderColor,
                onSelect = { next ->
                    tab = next
                    when (next) {
                        0 -> refreshPeers()
                        2 -> {
                            refreshQr()
                            refreshDiscovered()
                            refreshLocalIps()
                        }
                    }
                },
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
    }
    }
}
