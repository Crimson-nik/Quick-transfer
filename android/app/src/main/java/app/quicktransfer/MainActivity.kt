package app.quicktransfer

import android.content.Intent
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
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import java.util.Locale
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream

// Cobalt Topography Glass Palette (matches Desktop!)
private val DarkBg = Color(0xFF060A14)
private val DarkBgMid = Color(0xFF0B1224)
private val DarkBgEnd = Color(0xFF101C3A)
private val DarkCard = Color(0xB80E162B)
private val DarkAccent = Color(0xFF4F7CFF)
private val DarkHairline = Color(0x2893B4FF)

private val LightBg = Color(0xFFF4F6FB)
private val LightBgMid = Color(0xFFEEF2FA)
private val LightBgEnd = Color(0xFFE3EAF8)
private val LightCard = Color(0xD9FFFFFF)
private val LightAccent = Color(0xFF345CE0)
private val LightHairline = Color(0x200F172A)

data class PeerItem(
    val deviceId: String,
    val displayName: String,
    val platform: String,
    val lastIp: String,
    val lastPort: Int,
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
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ContextCompat.startForegroundService(this, Intent(this, QuickTransferService::class.java))

        val sharedUris = extractSharedUris(intent)
        val vaultDir = File(getExternalFilesDir(null) ?: filesDir, "vault").apply { mkdirs() }
        val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifEmpty { "Android Phone" }

        setContent {
            var isDark by remember { mutableStateOf(true) }
            val scheme = if (isDark) {
                darkColorScheme(
                    primary = DarkAccent,
                    onPrimary = Color.White,
                    background = DarkBg,
                    surface = DarkCard,
                    onBackground = Color(0xFFF1F5FF),
                    onSurface = Color(0xFFF1F5FF),
                )
            } else {
                lightColorScheme(
                    primary = LightAccent,
                    onPrimary = Color.White,
                    background = LightBg,
                    surface = LightCard,
                    onBackground = Color(0xFF0F172A),
                    onSurface = Color(0xFF0F172A),
                )
            }

            MaterialTheme(colorScheme = scheme) {
                QuickTransferScreen(
                    activity = this,
                    deviceName = deviceName,
                    vaultDir = vaultDir.absolutePath,
                    initialSharedUris = sharedUris,
                    isDark = isDark,
                    onToggleTheme = { isDark = !isDark },
                )
            }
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
    isDark: Boolean,
    onToggleTheme: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var tab by remember { mutableIntStateOf(0) } // 0=Devices, 1=Connect, 2=Settings
    var selectedPeer by remember { mutableStateOf<PeerItem?>(null) }
    var peers by remember { mutableStateOf<List<PeerItem>>(emptyList()) }
    var messages by remember { mutableStateOf<List<ChatItem>>(emptyList()) }
    var statusText by remember { mutableStateOf("Starting engine…") }
    var qrPin by remember { mutableStateOf("------") }
    var qrUri by remember { mutableStateOf("") }
    var addrInput by remember { mutableStateOf("") }
    var pinInput by remember { mutableStateOf("") }
    var uriInput by remember { mutableStateOf("") }
    var msgInput by remember { mutableStateOf("") }
    var showTrouble by remember { mutableStateOf(false) }
    var troubleText by remember { mutableStateOf("") }

    fun refreshPeers() {
        scope.launch {
            val raw = QuickTransferBridge.listPeers()
            runCatching {
                val obj = JSONObject(raw)
                if (obj.optBoolean("ok")) {
                    val arr = obj.optJSONArray("data") ?: JSONArray()
                    val parsed = buildList {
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
                    peers = parsed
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
                    qrUri = data.optString("uri", "")
                }
            }
        }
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
            statusText = "Sending ${uris.size} file(s)…"
            for (u in uris) {
                val tmp = copyUriToTemp(u) ?: continue
                QuickTransferBridge.sendFile(peer.deviceId, tmp.absolutePath)
                tmp.delete()
            }
            statusText = "Sent!"
            refreshMessages(peer.deviceId)
        }
    }

    LaunchedEffect(Unit) {
        val started = QuickTransferBridge.start(deviceName, vaultDir)
        runCatching {
            val obj = JSONObject(started)
            if (obj.optBoolean("ok")) {
                val port = obj.getJSONObject("data").optInt("port", 53318)
                statusText = "Ready on Wi-Fi (port $port)"
                refreshQr()
                refreshPeers()
                if (initialSharedUris.isNotEmpty()) {
                    statusText = "Pick a device to send ${initialSharedUris.size} shared file(s)"
                }
            } else {
                statusText = obj.optString("error", "Could not start engine")
            }
        }
    }

    val bgBrush = if (isDark) {
        Brush.verticalGradient(listOf(DarkBg, DarkBgMid, DarkBgEnd))
    } else {
        Brush.verticalGradient(listOf(LightBg, LightBgMid, LightBgEnd))
    }
    val glassBorder = BorderStroke(1.dp, if (isDark) DarkHairline else LightHairline)

    Scaffold(
        containerColor = Color.Transparent,
        modifier = Modifier.fillMaxSize().background(bgBrush),
        bottomBar = {
            if (selectedPeer == null) {
                NavigationBar(containerColor = MaterialTheme.colorScheme.surface) {
                    NavigationBarItem(
                        selected = tab == 0,
                        onClick = { tab = 0; refreshPeers() },
                        icon = { Icon(Icons.Default.Chat, contentDescription = null) },
                        label = { Text("Devices") },
                    )
                    NavigationBarItem(
                        selected = tab == 1,
                        onClick = { tab = 1; refreshQr() },
                        icon = { Icon(Icons.Default.QrCode, contentDescription = null) },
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
                        Text("${peer.platform} · Private Wi-Fi", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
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
                                                    statusText = if (JSONObject(res).optBoolean("ok")) {
                                                        "Saved copy to Downloads/QuickTransfer/${m.filename}"
                                                    } else {
                                                        "Could not save copy"
                                                    }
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
                    ) {
                        Text("Send")
                    }
                }
            } else {
                when (tab) {
                    0 -> {
                        Text("QuickTransfer", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                        Text(statusText, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
                        Spacer(Modifier.height(16.dp))
                        if (peers.isEmpty()) {
                            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                    Text("No devices connected yet", style = MaterialTheme.typography.titleMedium)
                                    Button(onClick = { tab = 1; refreshQr() }) {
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
                                                Text("${p.platform} · ${p.lastIp}:${p.lastPort}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.65f))
                                            }
                                            Icon(Icons.Default.ChevronRight, contentDescription = null)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    1 -> {
                        Text("Connect Device", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.height(12.dp))
                        Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth()) {
                            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                Text("Your Pairing Code", style = MaterialTheme.typography.titleMedium)
                                Text(qrPin, style = MaterialTheme.typography.headlineMedium, color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.Bold)
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(onClick = { refreshQr() }) { Text("New Code") }
                                }
                            }
                        }
                        Spacer(Modifier.height(12.dp))
                        Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth()) {
                            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                Text("Connect to PC / Phone", style = MaterialTheme.typography.titleMedium)
                                OutlinedTextField(value = addrInput, onValueChange = { addrInput = it }, label = { Text("IP:PORT (e.g. 192.168.1.10:53318)") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                                OutlinedTextField(value = pinInput, onValueChange = { pinInput = it }, label = { Text("6-digit code") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                                Button(
                                    onClick = {
                                        scope.launch {
                                            val raw = QuickTransferBridge.pairManual(addrInput, pinInput)
                                            val obj = JSONObject(raw)
                                            statusText = if (obj.optBoolean("ok")) {
                                                refreshPeers()
                                                tab = 0
                                                "Connected!"
                                            } else {
                                                obj.optString("error", "Could not connect")
                                            }
                                        }
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                ) { Text("Connect") }
                                OutlinedTextField(value = uriInput, onValueChange = { uriInput = it }, label = { Text("Or paste connect link") }, modifier = Modifier.fillMaxWidth(), singleLine = true)
                                OutlinedButton(
                                    onClick = {
                                        scope.launch {
                                            val raw = QuickTransferBridge.pairUri(uriInput)
                                            val obj = JSONObject(raw)
                                            statusText = if (obj.optBoolean("ok")) {
                                                refreshPeers()
                                                tab = 0
                                                "Connected!"
                                            } else {
                                                obj.optString("error", "Invalid link")
                                            }
                                        }
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                ) { Text("Connect via Link") }
                            }
                        }
                    }

                    2 -> {
                        Text("Settings", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                        Spacer(Modifier.height(12.dp))
                        Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth()) {
                            Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text("Appearance", fontWeight = FontWeight.SemiBold)
                                    Text(if (isDark) "Dark mode" else "Light mode", style = MaterialTheme.typography.bodySmall)
                                }
                                OutlinedButton(onClick = onToggleTheme) {
                                    Text(if (isDark) "Light" else "Dark")
                                }
                            }
                        }
                        Spacer(Modifier.height(10.dp))
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                            Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth()) {
                                Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text("All Files Access", fontWeight = FontWeight.SemiBold)
                                        Text("Recommended for fast browsing & saving anywhere.", style = MaterialTheme.typography.bodySmall)
                                    }
                                    OutlinedButton(onClick = {
                                        val intent = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION).apply {
                                            data = Uri.parse("package:${activity.packageName}")
                                        }
                                        activity.startActivity(intent)
                                    }) { Text("Allow") }
                                }
                            }
                            Spacer(Modifier.height(10.dp))
                        }
                        Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth()) {
                            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text("Troubleshoot Connection", fontWeight = FontWeight.SemiBold)
                                        Text("Check Wi-Fi & port status if devices can't connect.", style = MaterialTheme.typography.bodySmall)
                                    }
                                    OutlinedButton(onClick = {
                                        showTrouble = !showTrouble
                                        if (showTrouble) {
                                            scope.launch {
                                                troubleText = QuickTransferBridge.doctor()
                                            }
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
