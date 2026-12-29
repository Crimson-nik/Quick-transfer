package app.quicktransfer

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.util.Locale

// RustyFiles-inspired theme tokens live in ThemeSystem.kt

data class PeerItem(
    val deviceId: String,
    val displayName: String,
    val platform: String,
    val lastIp: String,
    val lastPort: Int,
)

data class DiscoveredItem(
    val deviceId: String,
    val displayName: String,
    val platform: String,
    val certSha256: String,
    val ip: String,
    val port: Int,
    val source: String,
)

data class PendingPairItem(
    val requestId: String,
    val deviceId: String,
    val displayName: String,
    val platform: String,
    val sasCode: String,
    val remoteIp: String,
)

data class OutgoingPairItem(
    val peerName: String,
    val addr: String,
    val pinnedFp: String,
    val requestId: String,
    val sasCode: String,
)

data class ChatItem(
    val msgId: String,
    val direction: String,
    val kind: String,
    val body: String,
    val filename: String?,
    val totalBytes: Long?,
    val accessiblePath: String?,
)

class MainActivity : ComponentActivity() {
    private val deepLinkState = mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ContextCompat.startForegroundService(this, Intent(this, QuickTransferService::class.java))

        deepLinkState.value = extractPairingUri(intent)
        val sharedUris = extractSharedUris(intent)
        val vaultDir = File(getExternalFilesDir(null) ?: filesDir, "vault").apply { mkdirs() }
        val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifEmpty { "Android Phone" }

        val initialTheme = QuickTransferThemes.load(this)

        setContent {
            var isDark by remember { mutableStateOf(initialTheme.isDark) }
            var themeMaterial by remember { mutableStateOf(initialTheme.material) }
            var themePalette by remember { mutableStateOf(initialTheme.paletteId) }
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

            fun persist(nextDark: Boolean = isDark, nextMat: ThemeMaterial = themeMaterial, nextPal: String = themePalette) {
                isDark = nextDark
                themeMaterial = nextMat
                themePalette = nextPal
                QuickTransferThemes.save(this@MainActivity, nextDark, nextMat, nextPal)
            }

            MaterialTheme(colorScheme = scheme) {
                QuickTransferScreen(
                    activity = this,
                    deviceName = deviceName,
                    vaultDir = vaultDir.absolutePath,
                    initialSharedUris = sharedUris,
                    pendingDeepLink = deepLinkState.value,
                    onConsumeDeepLink = { deepLinkState.value = null },
                    isDark = isDark,
                    themeMaterial = themeMaterial,
                    themePalette = themePalette,
                    tokens = tokens,
                    onSetDark = { persist(nextDark = it) },
                    onSetMaterial = { persist(nextMat = it) },
                    onSetPalette = { persist(nextPal = it) },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        extractPairingUri(intent)?.let { deepLinkState.value = it }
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

@Composable
fun QuickTransferScreen(
    activity: ComponentActivity,
    deviceName: String,
    vaultDir: String,
    initialSharedUris: List<Uri>,
    pendingDeepLink: String?,
    onConsumeDeepLink: () -> Unit,
    isDark: Boolean,
    themeMaterial: ThemeMaterial,
    themePalette: String,
    tokens: PaletteTokens,
    onSetDark: (Boolean) -> Unit,
    onSetMaterial: (ThemeMaterial) -> Unit,
    onSetPalette: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var engineReady by remember { mutableStateOf(false) }
    var tab by remember { mutableIntStateOf(0) } // 0=Devices, 1=Connect, 2=Settings
    var selectedPeer by remember { mutableStateOf<PeerItem?>(null) }
    var peers by remember { mutableStateOf<List<PeerItem>>(emptyList()) }
    var discovered by remember { mutableStateOf<List<DiscoveredItem>>(emptyList()) }
    var pendingPairs by remember { mutableStateOf<List<PendingPairItem>>(emptyList()) }
    var outgoingPair by remember { mutableStateOf<OutgoingPairItem?>(null) }
    var messages by remember { mutableStateOf<List<ChatItem>>(emptyList()) }
    var localIps by remember { mutableStateOf<List<String>>(emptyList()) }
    var listenPort by remember { mutableIntStateOf(53318) }
    var statusText by remember { mutableStateOf("Starting engine…") }
    var isErrorBanner by remember { mutableStateOf(false) }
    var isScanning by remember { mutableStateOf(false) }
    var showFallback by remember { mutableStateOf(false) }
    var qrPin by remember { mutableStateOf("------") }
    var addrInput by remember { mutableStateOf("") }
    var pinInput by remember { mutableStateOf("") }
    var uriInput by remember { mutableStateOf("") }
    var msgInput by remember { mutableStateOf("") }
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
                tab = 1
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

    fun startQrScan() {
        val granted = ContextCompat.checkSelfPermission(activity, Manifest.permission.CAMERA) ==
            PackageManager.PERMISSION_GRANTED
        if (granted) launchQrScanner() else cameraPermissionLauncher.launch(Manifest.permission.CAMERA)
    }

    fun copyUriToTemp(uri: Uri): File? {
        return runCatching {
            val name = activity.contentResolver.query(uri, null, null, null, null)?.use { c ->
                val idx = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                if (c.moveToFirst() && idx >= 0) c.getString(idx) else null
            } ?: "shared_file_${System.currentTimeMillis()}"
            val out = File(activity.cacheDir, name)
            activity.contentResolver.openInputStream(uri)?.use { input ->
                FileOutputStream(out).use { output -> input.copyTo(output) }
            }
            out
        }.getOrNull()
    }

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        val peer = selectedPeer ?: return@rememberLauncherForActivityResult
        scope.launch {
            setStatus("Sending ${uris.size} file(s)…")
            for (u in uris) {
                val tmp = copyUriToTemp(u) ?: continue
                QuickTransferBridge.sendFile(peer.deviceId, tmp.absolutePath)
                tmp.delete()
            }
            setStatus("Sent!")
            refreshMessages(peer.deviceId)
        }
    }

    // Boot engine
    LaunchedEffect(Unit) {
        val started = QuickTransferBridge.start(deviceName, vaultDir)
        runCatching {
            val obj = JSONObject(started)
            if (obj.optBoolean("ok")) {
                listenPort = obj.getJSONObject("data").optInt("port", 53318)
                engineReady = true
                setStatus("Ready on Wi-Fi / Hotspot (port $listenPort)")
                refreshQr()
                refreshPeers()
                refreshDiscovered()
                refreshLocalIps()
                if (initialSharedUris.isNotEmpty()) {
                    setStatus("Pick a device to send ${initialSharedUris.size} shared file(s)")
                }
            } else {
                setStatus(obj.optString("error", "Could not start engine"), error = true)
            }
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
            title = { Text("Connect with ${incoming.displayName}?") },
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
            title = { Text("Waiting for ${waiting.peerName}…") },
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

    Scaffold(
        containerColor = Color.Transparent,
        modifier = Modifier.fillMaxSize().background(bgBrush),
        bottomBar = {
            if (selectedPeer == null) {
                NavigationBar(containerColor = navBgColor) {
                    NavigationBarItem(
                        selected = tab == 0,
                        onClick = { tab = 0; refreshPeers() },
                        icon = { Icon(Icons.Default.Chat, contentDescription = null) },
                        label = { Text("Devices") },
                    )
                    NavigationBarItem(
                        selected = tab == 1,
                        onClick = { tab = 1; refreshQr(); refreshDiscovered(); refreshLocalIps() },
                        icon = { Icon(Icons.Default.QrCodeScanner, contentDescription = null) },
                        label = { Text("Connect") },
                    )
                    NavigationBarItem(
                        selected = tab == 2,
                        onClick = { tab = 2 },
                        icon = { Icon(Icons.Default.Settings, contentDescription = null) },
                        label = { Text("Settings") },
                    )
                }
            }
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(16.dp),
        ) {
            val peer = selectedPeer
            if (peer != null) {
                // Active Chat Thread
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                ) {
                    IconButton(onClick = { selectedPeer = null; refreshPeers() }) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                    }
                    Column(Modifier.weight(1f)) {
                        Text(peer.displayName, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                        Text("${peer.platform} · ${peer.lastIp.ifBlank { "Wi-Fi" }}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
                    }
                    IconButton(onClick = { refreshMessages(peer.deviceId) }) {
                        Icon(Icons.Default.Refresh, contentDescription = "Refresh")
                    }
                }

                LazyColumn(
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(messages, key = { it.msgId }) { m ->
                        val isSelf = m.direction == "send"
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = if (isSelf) Arrangement.End else Arrangement.Start,
                        ) {
                            Surface(
                                shape = RoundedCornerShape(14.dp),
                                color = if (isSelf) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
                                contentColor = if (isSelf) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                                border = if (isSelf) null else glassBorder,
                                modifier = Modifier.widthIn(max = 300.dp),
                            ) {
                                Column(Modifier.padding(12.dp)) {
                                    Text(m.filename ?: m.body, fontWeight = if (m.filename != null) FontWeight.SemiBold else FontWeight.Normal)
                                    if (m.totalBytes != null) {
                                        Text(
                                            formatBytes(m.totalBytes),
                                            style = MaterialTheme.typography.labelSmall,
                                        )
                                    }
                                    if (!isSelf && m.filename != null && m.accessiblePath != null) {
                                        Spacer(Modifier.height(6.dp))
                                        TextButton(
                                            onClick = {
                                                scope.launch {
                                                    val dl = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
                                                    val dest = File(File(dl, "QuickTransfer").apply { mkdirs() }, m.filename)
                                                    val res = QuickTransferBridge.saveAs(m.msgId, dest.absolutePath, false)
                                                    setStatus(
                                                        if (JSONObject(res).optBoolean("ok")) {
                                                            "Saved copy to Downloads/QuickTransfer/${m.filename}"
                                                        } else {
                                                            "Could not save copy"
                                                        },
                                                    )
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

                Spacer(Modifier.height(8.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    IconButton(onClick = { filePicker.launch(arrayOf("*/*")) }) {
                        Icon(Icons.Default.AttachFile, contentDescription = "Send file")
                    }
                    OutlinedTextField(
                        value = msgInput,
                        onValueChange = { msgInput = it },
                        placeholder = { Text("Message…") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    Button(
                        onClick = {
                            val text = msgInput.trim()
                            if (text.isNotEmpty()) {
                                msgInput = ""
                                scope.launch {
                                    QuickTransferBridge.sendMessage(peer.deviceId, text)
                                    refreshMessages(peer.deviceId)
                                }
                            }
                        },
                    ) { Text("Send") }
                }
            } else {
                // Inline status / error banner visible on ALL tabs (especially Connect!)
                if (statusText.isNotBlank()) {
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = if (isErrorBanner) Color(0x33F87171) else MaterialTheme.colorScheme.surface,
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
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 9.dp),
                        )
                    }
                }

                when (tab) {
                    0 -> {
                        Text("QuickTransfer", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.height(14.dp))
                        if (peers.isEmpty()) {
                            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                    Text("No paired devices yet", style = MaterialTheme.typography.titleMedium)
                                    Text(
                                        "Connect both devices to the same Wi-Fi or hotspot, then tap Connect.",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f),
                                    )
                                    Button(onClick = { tab = 1; refreshDiscovered(); refreshLocalIps() }) {
                                        Icon(Icons.Default.QrCodeScanner, contentDescription = null, modifier = Modifier.size(18.dp))
                                        Spacer(Modifier.width(8.dp))
                                        Text("Connect a Device")
                                    }
                                }
                            }
                        } else {
                            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                items(peers, key = { it.deviceId }) { p ->
                                    Surface(
                                        shape = RoundedCornerShape(14.dp),
                                        color = MaterialTheme.colorScheme.surface,
                                        border = glassBorder,
                                        modifier = Modifier.fillMaxWidth().clickable {
                                            selectedPeer = p
                                            refreshMessages(p.deviceId)
                                        },
                                    ) {
                                        Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                            Column(Modifier.weight(1f)) {
                                                Text(p.displayName, fontWeight = FontWeight.SemiBold)
                                                Text("${p.platform} · ${p.lastIp.ifBlank { "Wi-Fi" }}:${p.lastPort}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
                                            }
                                            Icon(Icons.Default.ChevronRight, contentDescription = null)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    1 -> {
                        Column(
                            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Text("Connect Device", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)

                            // 1. Primary 1-Tap Action: In-App QR Scanner
                            Button(
                                onClick = { startQrScan() },
                                modifier = Modifier.fillMaxWidth().height(50.dp),
                                shape = RoundedCornerShape(12.dp),
                            ) {
                                Icon(Icons.Default.QrCodeScanner, contentDescription = null)
                                Spacer(Modifier.width(8.dp))
                                Text("Scan QR Code on PC", fontWeight = FontWeight.SemiBold)
                            }

                            // 2. Nearby Devices (Auto-discovery + Hotspot Sweep)
                            Surface(
                                shape = RoundedCornerShape(14.dp),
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
                                            enabled = !isScanning,
                                            onClick = {
                                                scope.launch {
                                                    isScanning = true
                                                    setStatus("Scanning Wi-Fi / hotspot subnet…")
                                                    QuickTransferBridge.scanNetwork()
                                                    refreshDiscovered()
                                                    isScanning = false
                                                    setStatus(
                                                        if (discovered.isEmpty()) "No devices found yet. Allow TCP 53318 in PC Windows Firewall."
                                                        else "Scan complete!",
                                                    )
                                                }
                                            },
                                        ) {
                                            Text(if (isScanning) "Scanning…" else "Scan")
                                        }
                                    }

                                    if (discovered.isEmpty()) {
                                        Text(
                                            "Looking for QuickTransfer devices nearby…\nTip: if PC is on your hotspot, click 'Allow Firewall' on PC Connect screen.",
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f),
                                        )
                                    } else {
                                        discovered.forEach { d ->
                                            Surface(
                                                shape = RoundedCornerShape(10.dp),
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
                                                        Text("${d.platform} · ${d.ip}:${d.port} (${d.source})", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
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
                                shape = RoundedCornerShape(14.dp),
                                color = MaterialTheme.colorScheme.surface,
                                border = glassBorder,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Text("This Phone", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                                    Text(
                                        "$deviceName · ${(localIps.firstOrNull() ?: "Connect Wi-Fi")}:$listenPort",
                                        style = MaterialTheme.typography.bodySmall,
                                        fontFamily = FontFamily.Monospace,
                                        color = MaterialTheme.colorScheme.primary,
                                    )
                                    Text("Fallback PIN: $qrPin", style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
                                }
                            }

                            // 4. Collapsible Manual Fallback
                            Surface(
                                shape = RoundedCornerShape(14.dp),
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
                                            modifier = Modifier.fillMaxWidth(),
                                            singleLine = true,
                                        )
                                        OutlinedButton(
                                            onClick = { pairWithUri(uriInput) },
                                            modifier = Modifier.fillMaxWidth(),
                                        ) { Text("Connect via Link") }

                                        HorizontalDivider()

                                        OutlinedTextField(
                                            value = addrInput,
                                            onValueChange = { addrInput = it },
                                            label = { Text("PC IP:PORT (e.g. 10.222.239.60:53318)") },
                                            modifier = Modifier.fillMaxWidth(),
                                            singleLine = true,
                                        )
                                        OutlinedTextField(
                                            value = pinInput,
                                            onValueChange = { pinInput = it },
                                            label = { Text("6-digit code shown on PC") },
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

                    2 -> {
                        Column(
                            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Text("Settings", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)

                            // RustyFiles-style Appearance Card (synced with PC)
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
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                                        ThemeMaterial.entries.forEach { mat ->
                                            val selected = themeMaterial == mat
                                            Surface(
                                                shape = RoundedCornerShape(12.dp),
                                                color = if (selected) tokens.accent.copy(alpha = 0.18f) else tokens.windowBg.copy(alpha = 0.55f),
                                                border = BorderStroke(1.dp, if (selected) tokens.accent else cardBorderColor),
                                                modifier = Modifier.weight(1f).clickable { onSetMaterial(mat) },
                                            ) {
                                                Column(Modifier.padding(horizontal = 10.dp, vertical = 10.dp)) {
                                                    Text(mat.label, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                                                    Text(mat.hint, style = MaterialTheme.typography.labelSmall, color = tokens.muted, maxLines = 1)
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
                                                    shape = RoundedCornerShape(12.dp),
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

                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                                Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                    Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Text("All Files Access", fontWeight = FontWeight.SemiBold)
                                            Text("Recommended for fast browsing & saving anywhere.", style = MaterialTheme.typography.bodySmall, color = tokens.muted)
                                        }
                                        OutlinedButton(onClick = {
                                            val intent = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION).apply {
                                                data = Uri.parse("package:${activity.packageName}")
                                            }
                                            activity.startActivity(intent)
                                        }) { Text("Allow") }
                                    }
                                }
                            }
                            Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surface, border = glassBorder, modifier = Modifier.fillMaxWidth()) {
                                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Text("Troubleshoot Connection", fontWeight = FontWeight.SemiBold)
                                            Text("Check Wi-Fi & port status if devices can't connect.", style = MaterialTheme.typography.bodySmall, color = tokens.muted)
                                        }
                                        OutlinedButton(onClick = {
                                            showTrouble = !showTrouble
                                            if (showTrouble) {
                                                scope.launch { troubleText = QuickTransferBridge.doctor() }
                                            }
                                        }) { Text(if (showTrouble) "Hide" else "Check") }
                                    }
                                    if (showTrouble && troubleText.isNotEmpty()) {
                                        Text(troubleText.take(400), style = MaterialTheme.typography.bodySmall)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun formatBytes(bytes: Long): String {
    val kb = bytes / 1024.0
    val mb = kb / 1024.0
    val gb = mb / 1024.0
    return when {
        gb >= 1 -> String.format(Locale.US, "%.2f GiB", gb)
        mb >= 1 -> String.format(Locale.US, "%.1f MiB", mb)
        kb >= 1 -> String.format(Locale.US, "%.0f KiB", kb)
        else -> "$bytes B"
    }
}
