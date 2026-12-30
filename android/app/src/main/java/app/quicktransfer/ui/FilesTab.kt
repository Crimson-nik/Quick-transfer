package app.quicktransfer.ui

import android.graphics.Bitmap
import android.os.Environment
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quicktransfer.PaletteTokens
import app.quicktransfer.QuickTransferBridge
import app.quicktransfer.data.PeerItem
import app.quicktransfer.util.FileActions
import app.quicktransfer.util.FileEntryItem
import app.quicktransfer.util.MediaQuery
import app.quicktransfer.util.StorageVolumeInfo
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale

sealed class FilesRoute {
    data object Home : FilesRoute()
    data class Folder(val dir: File, val rootDir: File, val rootLabel: String) : FilesRoute()
    data class Category(val id: String, val title: String) : FilesRoute()
}

private data class CategoryTileSpec(
    val id: String,
    val label: String,
    val tintCategory: String,
)

private val categoryTiles = listOf(
    CategoryTileSpec("images", "Images", "images"),
    CategoryTileSpec("videos", "Videos", "videos"),
    CategoryTileSpec("audio", "Audio", "audio"),
    CategoryTileSpec("documents", "Documents", "documents"),
    CategoryTileSpec("downloads", "Downloads", "downloads"),
    CategoryTileSpec("apks", "APKs", "apks"),
    CategoryTileSpec("qt_saved", "QT Saved", "qt_saved"),
    CategoryTileSpec("archives", "Archives", "archives"),
)

@Composable
fun FilesTab(
    activity: ComponentActivity,
    vaultDir: String,
    hasAllFilesAccess: Boolean,
    peers: List<PeerItem>,
    tokens: PaletteTokens,
    borderColor: Color,
    onSendPaths: (List<String>) -> Unit,
    onBackAtRoot: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val internalRoot = remember { Environment.getExternalStorageDirectory() }
    val glassBorder = remember(borderColor) { BorderStroke(1.dp, borderColor) }

    var route by remember { mutableStateOf<FilesRoute>(FilesRoute.Home) }
    var refreshTick by remember { mutableIntStateOf(0) }
    var selectedPaths by remember { mutableStateOf<Set<String>>(emptySet()) }

    // Search state (pure-Rust nativeSearchFiles)
    var searchQuery by remember { mutableStateOf("") }
    var searchCategory by remember { mutableStateOf("all") }
    var searchAllStorage by remember { mutableStateOf(true) }
    var searchResults by remember { mutableStateOf<List<FileEntryItem>>(emptyList()) }
    var searchElapsedMs by remember { mutableLongStateOf(0L) }
    var searchTruncated by remember { mutableStateOf(false) }
    var isSearching by remember { mutableStateOf(false) }

    // Sort state
    var sortKey by remember { mutableStateOf("name") } // name, size, newest
    var sortAsc by remember { mutableStateOf(true) }

    // Loaded data
    var volumes by remember { mutableStateOf<List<StorageVolumeInfo>>(emptyList()) }
    var shortcuts by remember { mutableStateOf(MediaQuery.detectShortcuts(vaultDir)) }
    var recentFiles by remember { mutableStateOf<List<FileEntryItem>>(emptyList()) }
    var vaultSegments by remember { mutableStateOf<List<MeterSegmentItem>>(emptyList()) }
    var folderEntries by remember { mutableStateOf<List<FileEntryItem>>(emptyList()) }
    var categoryEntries by remember { mutableStateOf<List<FileEntryItem>>(emptyList()) }

    // Dialogs
    var showNewFolderDialog by remember { mutableStateOf(false) }
    var newFolderName by remember { mutableStateOf("") }
    var renameTarget by remember { mutableStateOf<FileEntryItem?>(null) }
    var renameInput by remember { mutableStateOf("") }
    var deleteTarget by remember { mutableStateOf<FileEntryItem?>(null) }

    // Refresh volumes / shortcuts / recent files on Home
    LaunchedEffect(route, refreshTick, hasAllFilesAccess) {
        when (val r = route) {
            FilesRoute.Home -> {
                volumes = MediaQuery.detectStorageVolumes(activity)
                shortcuts = MediaQuery.detectShortcuts(vaultDir)
                recentFiles = MediaQuery.queryRecentFiles(activity, vaultDir, limit = 24)
                val vRoot = File(vaultDir)
                val cats = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                    val map = linkedMapOf(
                        "Images" to 0L,
                        "Videos" to 0L,
                        "Documents" to 0L,
                        "Audio" to 0L,
                        "Other" to 0L,
                    )
                    if (vRoot.exists()) {
                        vRoot.walkTopDown().maxDepth(3).filter { it.isFile && !it.name.startsWith(".") }.forEach { f ->
                            val c = MediaQuery.classifyCategory(f.name, isDir = false)
                            val bucket = when (c) {
                                "Images" -> "Images"
                                "Videos" -> "Videos"
                                "Documents" -> "Documents"
                                "Audio" -> "Audio"
                                else -> "Other"
                            }
                            map[bucket] = (map[bucket] ?: 0L) + f.length()
                        }
                    }
                    map
                }
                vaultSegments = listOf(
                    MeterSegmentItem("Images", cats["Images"] ?: 0L, Color(0xFF3EC8AB)),
                    MeterSegmentItem("Videos", cats["Videos"] ?: 0L, Color(0xFF688DFF)),
                    MeterSegmentItem("Documents", cats["Documents"] ?: 0L, Color(0xFFFFB254)),
                    MeterSegmentItem("Audio", cats["Audio"] ?: 0L, Color(0xFFFB7185)),
                    MeterSegmentItem("Other", cats["Other"] ?: 0L, Color(0xFFC68FFF)),
                )
            }
            is FilesRoute.Folder -> {
                folderEntries = MediaQuery.listFolderEntries(r.dir)
            }
            is FilesRoute.Category -> {
                categoryEntries = MediaQuery.queryCategoryFiles(activity, r.id, vaultDir, limit = 250)
            }
        }
    }

    // Fast debounced Rust search across current folder or full internal storage
    LaunchedEffect(searchQuery, searchCategory, searchAllStorage, route, refreshTick) {
        val q = searchQuery.trim()
        if (q.isEmpty() && searchCategory == "all") {
            searchResults = emptyList()
            isSearching = false
            searchElapsedMs = 0L
            searchTruncated = false
            return@LaunchedEffect
        }
        if (route !is FilesRoute.Home && route !is FilesRoute.Folder) return@LaunchedEffect
        isSearching = true
        delay(150)
        val searchRoot = when {
            route is FilesRoute.Folder && !searchAllStorage -> (route as FilesRoute.Folder).dir
            else -> internalRoot
        }
        val raw = QuickTransferBridge.searchFiles(
            rootDir = searchRoot.absolutePath,
            query = q,
            maxResults = 90,
            category = searchCategory,
        )
        runCatching {
            val obj = JSONObject(raw)
            if (obj.optBoolean("ok")) {
                val data = obj.getJSONObject("data")
                searchElapsedMs = data.optLong("elapsed_ms", 0L)
                searchTruncated = data.optBoolean("truncated", false)
                val arr = data.optJSONArray("entries") ?: JSONArray()
                searchResults = buildList {
                    for (i in 0 until arr.length()) {
                        val e = arr.getJSONObject(i)
                        add(
                            FileEntryItem(
                                path = e.optString("path"),
                                name = e.optString("name"),
                                isDir = e.optBoolean("is_dir", false),
                                size = e.optLong("size", 0L),
                                modifiedSecs = e.optLong("modified_secs", 0L),
                                category = e.optString("category", "Other"),
                                parentPath = e.optString("parent_path", ""),
                            ),
                        )
                    }
                }
            } else {
                searchResults = emptyList()
            }
        }.onFailure {
            searchResults = emptyList()
        }
        isSearching = false
    }

    fun navigateUpOrHome() {
        when {
            selectedPaths.isNotEmpty() -> selectedPaths = emptySet()
            searchQuery.isNotBlank() || searchCategory != "all" -> {
                searchQuery = ""
                searchCategory = "all"
            }
            route is FilesRoute.Folder -> {
                val f = route as FilesRoute.Folder
                val parent = f.dir.parentFile
                if (f.dir.absolutePath != f.rootDir.absolutePath && parent != null && parent.absolutePath.startsWith(f.rootDir.absolutePath)) {
                    route = f.copy(dir = parent)
                } else {
                    route = FilesRoute.Home
                }
            }
            route is FilesRoute.Category -> {
                route = FilesRoute.Home
            }
            else -> onBackAtRoot()
        }
    }

    // Native Android Back gesture / button integration
    BackHandler { navigateUpOrHome() }

    fun openFolder(dir: File, rootDir: File = internalRoot, rootLabel: String = "Internal") {
        dir.mkdirs()
        searchQuery = ""
        searchCategory = "all"
        selectedPaths = emptySet()
        val effectiveRoot = if (dir.absolutePath.startsWith(rootDir.absolutePath)) rootDir else dir
        val effectiveLabel = if (effectiveRoot.absolutePath == internalRoot.absolutePath) "Internal" else rootLabel
        route = FilesRoute.Folder(dir = dir, rootDir = effectiveRoot, rootLabel = effectiveLabel)
    }

    fun sortEntries(list: List<FileEntryItem>): List<FileEntryItem> {
        val base = when (sortKey) {
            "size" -> list.sortedWith(
                compareByDescending<FileEntryItem> { it.isDir }
                    .thenBy { if (sortAsc) it.size else -it.size }
                    .thenBy { it.name.lowercase(Locale.US) },
            )
            "newest" -> list.sortedWith(
                compareByDescending<FileEntryItem> { it.isDir }
                    .thenBy { if (sortAsc) -it.modifiedSecs else it.modifiedSecs }
                    .thenBy { it.name.lowercase(Locale.US) },
            )
            else -> list.sortedWith(
                compareByDescending<FileEntryItem> { it.isDir }
                    .thenBy { if (sortAsc) it.name.lowercase(Locale.US) else "" }
                    .thenByDescending { if (!sortAsc) it.name.lowercase(Locale.US) else "" },
            )
        }
        return base
    }

    fun toggleSelect(path: String) {
        selectedPaths = if (path in selectedPaths) selectedPaths - path else selectedPaths + path
    }

    // New Folder Dialog
    val activeFolderRoute = route as? FilesRoute.Folder
    if (showNewFolderDialog && activeFolderRoute != null) {
        AlertDialog(
            onDismissRequest = { showNewFolderDialog = false },
            shape = RoundedCornerShape(24.dp),
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("New Folder", fontWeight = FontWeight.Bold, color = tokens.text) },
            text = {
                OutlinedTextField(
                    value = newFolderName,
                    onValueChange = { newFolderName = it },
                    label = { Text("Folder name") },
                    singleLine = true,
                    shape = RoundedCornerShape(999.dp),
                    colors = qtTextFieldColors(tokens),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                Button(
                    shape = RoundedCornerShape(999.dp),
                    onClick = {
                        val name = newFolderName.trim()
                        if (name.isEmpty() || name.contains('/') || name.contains('\\') || name == "." || name == "..") {
                            Toast.makeText(activity, "Enter a valid folder name.", Toast.LENGTH_SHORT).show()
                        } else {
                            val target = File(activeFolderRoute.dir, name)
                            if (target.mkdir()) {
                                Toast.makeText(activity, "Created '$name'", Toast.LENGTH_SHORT).show()
                                showNewFolderDialog = false
                                newFolderName = ""
                                refreshTick++
                            } else {
                                Toast.makeText(activity, "Could not create folder (check permissions).", Toast.LENGTH_LONG).show()
                            }
                        }
                    },
                ) { Text("Create") }
            },
            dismissButton = {
                TextButton(onClick = { showNewFolderDialog = false }) { Text("Cancel") }
            },
        )
    }

    // Rename Dialog
    val ren = renameTarget
    if (ren != null) {
        AlertDialog(
            onDismissRequest = { renameTarget = null },
            shape = RoundedCornerShape(24.dp),
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("Rename", fontWeight = FontWeight.Bold, color = tokens.text) },
            text = {
                OutlinedTextField(
                    value = renameInput,
                    onValueChange = { renameInput = it },
                    label = { Text("New name") },
                    singleLine = true,
                    shape = RoundedCornerShape(999.dp),
                    colors = qtTextFieldColors(tokens),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                Button(
                    shape = RoundedCornerShape(999.dp),
                    onClick = {
                        val next = renameInput.trim()
                        if (next.isEmpty() || next.contains('/') || next.contains('\\') || next == "." || next == "..") {
                            Toast.makeText(activity, "Enter a valid name.", Toast.LENGTH_SHORT).show()
                        } else {
                            val src = File(ren.path)
                            val dst = File(src.parentFile, next)
                            if (dst.exists()) {
                                Toast.makeText(activity, "An item named '$next' already exists.", Toast.LENGTH_SHORT).show()
                            } else if (src.renameTo(dst)) {
                                Toast.makeText(activity, "Renamed to '$next'", Toast.LENGTH_SHORT).show()
                                selectedPaths = selectedPaths - ren.path
                                renameTarget = null
                                refreshTick++
                            } else {
                                Toast.makeText(activity, "Could not rename item.", Toast.LENGTH_LONG).show()
                            }
                        }
                    },
                ) { Text("Save") }
            },
            dismissButton = {
                TextButton(onClick = { renameTarget = null }) { Text("Cancel") }
            },
        )
    }

    // Delete Confirmation Dialog
    val del = deleteTarget
    if (del != null) {
        AlertDialog(
            onDismissRequest = { deleteTarget = null },
            shape = RoundedCornerShape(24.dp),
            containerColor = tokens.contentBg,
            titleContentColor = tokens.text,
            textContentColor = tokens.text,
            title = { Text("Delete '${del.name}'?", fontWeight = FontWeight.Bold, color = tokens.text) },
            text = {
                Text(
                    if (del.isDir) "This permanently deletes the folder and everything inside it."
                    else "This permanently deletes the file from storage.",
                )
            },
            confirmButton = {
                Button(
                    shape = RoundedCornerShape(999.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFDC2626), contentColor = Color.White),
                    onClick = {
                        val ok = runCatching { File(del.path).deleteRecursively() }.getOrDefault(false)
                        if (ok) {
                            selectedPaths = selectedPaths - del.path
                            Toast.makeText(activity, "Deleted '${del.name}'", Toast.LENGTH_SHORT).show()
                            refreshTick++
                        } else {
                            Toast.makeText(activity, "Could not delete '${del.name}'.", Toast.LENGTH_LONG).show()
                        }
                        deleteTarget = null
                    },
                ) { Text("Delete") }
            },
            dismissButton = {
                TextButton(onClick = { deleteTarget = null }) { Text("Cancel") }
            },
        )
    }

    CompositionLocalProvider(LocalContentColor provides tokens.text) {
    Box(modifier = Modifier.fillMaxSize()) {
        Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            // Top Header
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                if (route !is FilesRoute.Home) {
                    Surface(
                        shape = CircleShape,
                        color = tokens.contentBg.copy(alpha = 0.72f),
                        contentColor = tokens.text,
                        border = glassBorder,
                        modifier = Modifier.size(38.dp).clip(CircleShape).clickable { navigateUpOrHome() },
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", modifier = Modifier.size(18.dp))
                        }
                    }
                }
                Column(Modifier.weight(1f)) {
                    Text(
                        when (val r = route) {
                            FilesRoute.Home -> "My Files"
                            is FilesRoute.Folder -> r.dir.name.ifBlank { r.rootLabel }
                            is FilesRoute.Category -> r.title
                        },
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (route is FilesRoute.Home) {
                        Text(
                            if (hasAllFilesAccess) "Recent files, shortcuts & storage"
                            else "Allow All Files Access in Settings for full browsing",
                            fontSize = 11.sp,
                            color = tokens.muted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                if (route is FilesRoute.Folder) {
                    Surface(
                        shape = RoundedCornerShape(999.dp),
                        color = tokens.contentBg.copy(alpha = 0.72f),
                        contentColor = tokens.text,
                        border = glassBorder,
                        modifier = Modifier.clip(RoundedCornerShape(999.dp)).clickable {
                            newFolderName = ""
                            showNewFolderDialog = true
                        },
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        ) {
                            Icon(Icons.Default.CreateNewFolder, contentDescription = "New folder", modifier = Modifier.size(16.dp), tint = tokens.accent)
                            Text("New", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
                Surface(
                    shape = CircleShape,
                    color = tokens.contentBg.copy(alpha = 0.72f),
                    contentColor = tokens.text,
                    border = glassBorder,
                    modifier = Modifier.size(38.dp).clip(CircleShape).clickable { refreshTick++ },
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(Icons.Default.Refresh, contentDescription = "Refresh", modifier = Modifier.size(18.dp))
                    }
                }
            }

            // Pill-shaped Rust Search Bar (shown on Home & Folder)
            if (route is FilesRoute.Home || route is FilesRoute.Folder) {
                Surface(
                    shape = RoundedCornerShape(999.dp),
                    color = tokens.contentBg.copy(alpha = 0.8f),
                    contentColor = tokens.text,
                    border = BorderStroke(
                        1.dp,
                        if (searchQuery.isNotBlank() || searchCategory != "all") tokens.accent.copy(alpha = 0.7f) else borderColor,
                    ),
                    modifier = Modifier.fillMaxWidth().height(48.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.fillMaxSize().padding(horizontal = 14.dp),
                    ) {
                        Icon(Icons.Default.Search, contentDescription = null, tint = tokens.accent, modifier = Modifier.size(19.dp))
                        Spacer(Modifier.width(8.dp))
                        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                            if (searchQuery.isEmpty()) {
                                Text(
                                    if (route is FilesRoute.Folder && !searchAllStorage) "Search in ${(route as FilesRoute.Folder).dir.name}…"
                                    else "Search all files…",
                                    fontSize = 13.sp,
                                    color = tokens.muted,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            androidx.compose.foundation.text.BasicTextField(
                                value = searchQuery,
                                onValueChange = { searchQuery = it },
                                singleLine = true,
                                textStyle = LocalTextStyle.current.copy(color = tokens.text, fontSize = 13.5.sp),
                                cursorBrush = androidx.compose.ui.graphics.SolidColor(tokens.accent),
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                        if (isSearching) {
                            CircularProgressIndicator(strokeWidth = 2.dp, color = tokens.accent, modifier = Modifier.size(16.dp))
                        } else if (searchQuery.isNotEmpty() || searchCategory != "all") {
                            IconButton(
                                modifier = Modifier.size(26.dp),
                                onClick = { searchQuery = ""; searchCategory = "all" },
                            ) {
                                Icon(Icons.Default.Close, contentDescription = "Clear search", modifier = Modifier.size(16.dp))
                            }
                        } else if (route is FilesRoute.Folder) {
                            PillChip(
                                label = if (searchAllStorage) "All" else "Here",
                                active = !searchAllStorage,
                                tokens = tokens,
                                borderColor = borderColor,
                                onClick = { searchAllStorage = !searchAllStorage },
                            )
                        }
                    }
                }
            }

            // Active Rust Search Results Overlay
            val isSearchActive = (searchQuery.isNotBlank() || searchCategory != "all") &&
                (route is FilesRoute.Home || route is FilesRoute.Folder)
            if (isSearchActive) {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf(
                        "all" to "All",
                        "images" to "Images",
                        "videos" to "Videos",
                        "audio" to "Audio",
                        "documents" to "Docs",
                        "apks" to "APKs",
                        "archives" to "Archives",
                    ).forEach { (id, label) ->
                        PillChip(
                            label = label,
                            active = searchCategory == id,
                            tokens = tokens,
                            borderColor = borderColor,
                            onClick = { searchCategory = id },
                        )
                    }
                }
                Text(
                    "${searchResults.size}${if (searchTruncated) "+" else ""} match(es) · ${searchElapsedMs} ms",
                    fontSize = 11.sp,
                    color = tokens.muted,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
                if (searchResults.isEmpty() && !isSearching) {
                    Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                        Text("No files match your search.", fontSize = 13.sp, color = tokens.muted)
                    }
                } else {
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(bottom = 110.dp),
                        verticalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        items(searchResults, key = { it.path }) { item ->
                            FileRowCard(
                                item = item,
                                selected = item.path in selectedPaths,
                                tokens = tokens,
                                border = glassBorder,
                                subtitleExtra = item.parentPath.removePrefix(internalRoot.absolutePath).ifBlank { "/" },
                                onToggleSelect = { toggleSelect(item.path) },
                                onOpen = {
                                    if (item.isDir) {
                                        openFolder(File(item.path))
                                    } else {
                                        val err = FileActions.openFile(activity, item.path, item.name)
                                        if (err != null) Toast.makeText(activity, err, Toast.LENGTH_LONG).show()
                                    }
                                },
                                onRename = { renameTarget = item; renameInput = item.name },
                                onDelete = { deleteTarget = item },
                            )
                        }
                    }
                }
            } else {
                when (val r = route) {
                    FilesRoute.Home -> {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .verticalScroll(rememberScrollState())
                                .padding(bottom = 96.dp),
                            verticalArrangement = Arrangement.spacedBy(16.dp),
                        ) {
                            // 1. Recent Files Strip
                            if (recentFiles.isNotEmpty()) {
                                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    SectionHeader("Recent files", tokens)
                                    LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                        items(recentFiles, key = { it.path }) { item ->
                                            RecentFileCard(
                                                item = item,
                                                selected = item.path in selectedPaths,
                                                tokens = tokens,
                                                border = glassBorder,
                                                onToggleSelect = { toggleSelect(item.path) },
                                                onOpen = {
                                                    val err = FileActions.openFile(activity, item.path, item.name)
                                                    if (err != null) Toast.makeText(activity, err, Toast.LENGTH_LONG).show()
                                                },
                                            )
                                        }
                                    }
                                }
                            }

                            // 2. Categories 2x4 Grid
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                SectionHeader("Categories", tokens)
                                categoryTiles.chunked(2).forEach { pair ->
                                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                                        pair.forEach { spec ->
                                            val vis = categoryVisual(spec.tintCategory, tokens.accent)
                                            Surface(
                                                shape = RoundedCornerShape(20.dp),
                                                color = tokens.contentBg.copy(alpha = 0.72f),
                                                contentColor = tokens.text,
                                                border = glassBorder,
                                                modifier = Modifier
                                                    .weight(1f)
                                                    .clip(RoundedCornerShape(20.dp))
                                                    .clickable {
                                                        when (spec.id) {
                                                            "downloads" -> openFolder(
                                                                Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
                                                                internalRoot,
                                                                "Internal",
                                                            )
                                                            else -> {
                                                                selectedPaths = emptySet()
                                                                route = FilesRoute.Category(spec.id, spec.label)
                                                            }
                                                        }
                                                    },
                                            ) {
                                                Row(
                                                    verticalAlignment = Alignment.CenterVertically,
                                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 14.dp),
                                                ) {
                                                    Box(
                                                        contentAlignment = Alignment.Center,
                                                        modifier = Modifier
                                                            .size(36.dp)
                                                            .clip(CircleShape)
                                                            .background(vis.tint.copy(alpha = 0.18f)),
                                                    ) {
                                                        Icon(vis.icon, contentDescription = null, tint = vis.tint, modifier = Modifier.size(19.dp))
                                                    }
                                                    Text(spec.label, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp, maxLines = 1)
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 3. Quick Shortcuts (WhatsApp, Camera, Screenshots, Telegram, QT Saved, Vault)
                            if (shortcuts.isNotEmpty()) {
                                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    SectionHeader("Shortcuts", tokens)
                                    shortcuts.chunked(2).forEach { pair ->
                                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                                            pair.forEach { sc ->
                                                val vis = categoryVisual(sc.category, tokens.accent)
                                                val isWa = sc.id.startsWith("wa")
                                                val badgeColor = if (isWa) Color(0xFF25D366) else vis.tint
                                                Surface(
                                                    shape = RoundedCornerShape(20.dp),
                                                    color = tokens.contentBg.copy(alpha = 0.68f),
                                                    contentColor = tokens.text,
                                                    border = glassBorder,
                                                    modifier = Modifier
                                                        .weight(1f)
                                                        .clip(RoundedCornerShape(20.dp))
                                                        .clickable { openFolder(sc.dir, internalRoot, "Internal") },
                                                ) {
                                                    Row(
                                                        verticalAlignment = Alignment.CenterVertically,
                                                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                                                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp),
                                                    ) {
                                                        Box(
                                                            contentAlignment = Alignment.Center,
                                                            modifier = Modifier
                                                                .size(34.dp)
                                                                .clip(CircleShape)
                                                                .background(badgeColor.copy(alpha = 0.18f)),
                                                        ) {
                                                            Icon(vis.icon, contentDescription = null, tint = badgeColor, modifier = Modifier.size(18.dp))
                                                        }
                                                        Column(Modifier.weight(1f)) {
                                                            Text(sc.label, fontWeight = FontWeight.SemiBold, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                                            Text(sc.subtitle, fontSize = 10.5.sp, color = tokens.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                                        }
                                                    }
                                                }
                                            }
                                            if (pair.size == 1) Spacer(Modifier.weight(1f))
                                        }
                                    }
                                }
                            }

                            // 4. Storage Section (Internal Storage + SD Card + App Vault)
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                SectionHeader("Storage", tokens)
                                volumes.forEach { vol ->
                                    Surface(
                                        shape = RoundedCornerShape(22.dp),
                                        color = tokens.contentBg.copy(alpha = 0.78f),
                                        contentColor = tokens.text,
                                        border = glassBorder,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(22.dp))
                                            .clickable { openFolder(vol.root, vol.root, vol.label) },
                                    ) {
                                        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                                Box(
                                                    contentAlignment = Alignment.Center,
                                                    modifier = Modifier
                                                        .size(40.dp)
                                                        .clip(CircleShape)
                                                        .background(tokens.accent.copy(alpha = 0.18f)),
                                                ) {
                                                    Icon(
                                                        if (vol.isRemovable) Icons.Default.SdStorage else Icons.Default.Smartphone,
                                                        contentDescription = null,
                                                        tint = tokens.accent,
                                                        modifier = Modifier.size(21.dp),
                                                    )
                                                }
                                                Column(Modifier.weight(1f)) {
                                                    Text(vol.label, fontWeight = FontWeight.Bold, fontSize = 14.5.sp)
                                                    Text(
                                                        "${FileActions.formatBytes(vol.usedBytes)} / ${FileActions.formatBytes(vol.totalBytes)} · ${FileActions.formatBytes(vol.freeBytes)} free",
                                                        fontSize = 11.5.sp,
                                                        color = tokens.muted,
                                                    )
                                                }
                                                Icon(Icons.Default.ChevronRight, contentDescription = null, tint = tokens.muted)
                                            }
                                            LinearProgressIndicator(
                                                progress = { vol.usedFraction },
                                                color = if (vol.usedFraction > 0.9f) Color(0xFFF87171) else tokens.accent,
                                                trackColor = borderColor,
                                                modifier = Modifier.fillMaxWidth().height(7.dp).clip(RoundedCornerShape(999.dp)),
                                            )
                                        }
                                    }
                                }
                                Surface(
                                    shape = RoundedCornerShape(20.dp),
                                    color = tokens.contentBg.copy(alpha = 0.68f),
                                    contentColor = tokens.text,
                                    border = glassBorder,
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(20.dp))
                                        .clickable { openFolder(File(vaultDir), File(vaultDir), "App Vault") },
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                                        modifier = Modifier.padding(14.dp),
                                    ) {
                                        Box(
                                            contentAlignment = Alignment.Center,
                                            modifier = Modifier
                                                .size(36.dp)
                                                .clip(CircleShape)
                                                .background(Color(0xFF14B87A).copy(alpha = 0.18f)),
                                        ) {
                                            Icon(Icons.Default.Security, contentDescription = null, tint = Color(0xFF14B87A), modifier = Modifier.size(19.dp))
                                        }
                                        Column(Modifier.weight(1f)) {
                                            Text("QuickTransfer Vault", fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                                            Text("Sorted files received over Wi-Fi", fontSize = 11.sp, color = tokens.muted)
                                        }
                                        Icon(Icons.Default.ChevronRight, contentDescription = null, tint = tokens.muted)
                                    }
                                }
                                val totalVault = vaultSegments.sumOf { it.bytes }
                                AndroidContextMeter(
                                    title = "Vault Storage Dial",
                                    limitBytes = maxOf(totalVault * 2L, 64L * 1024L * 1024L),
                                    items = vaultSegments,
                                    tokens = tokens,
                                    borderColor = borderColor,
                                    defaultOpen = false,
                                )
                            }
                        }
                    }

                    is FilesRoute.Folder -> {
                        // Clickable auto-scrolling breadcrumbs
                        val crumbScroll = rememberScrollState()
                        val rel = r.dir.absolutePath.removePrefix(r.rootDir.absolutePath).trim('/')
                        val segments = remember(rel) { if (rel.isEmpty()) emptyList() else rel.split('/') }
                        LaunchedEffect(r.dir.absolutePath) {
                            crumbScroll.animateScrollTo(crumbScroll.maxValue)
                        }
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            if (segments.isNotEmpty()) {
                                val parentDir = r.dir.parentFile
                                val parentLabel = if (segments.size == 1) r.rootLabel else segments[segments.lastIndex - 1]
                                if (parentDir != null && parentDir.absolutePath.startsWith(r.rootDir.absolutePath)) {
                                    PillChip(
                                        label = "Up",
                                        active = false,
                                        tokens = tokens,
                                        borderColor = tokens.accent.copy(alpha = 0.55f),
                                        leadingIcon = Icons.Default.ArrowUpward,
                                        onClick = {
                                            route = r.copy(dir = parentDir)
                                            selectedPaths = emptySet()
                                        },
                                    )
                                }
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                                modifier = Modifier.weight(1f).horizontalScroll(crumbScroll),
                            ) {
                                PillChip(
                                    label = r.rootLabel,
                                    active = segments.isEmpty(),
                                    tokens = tokens,
                                    borderColor = borderColor,
                                    leadingIcon = Icons.Default.Home,
                                    onClick = { route = r.copy(dir = r.rootDir); selectedPaths = emptySet() },
                                )
                                var accum = r.rootDir
                                segments.forEachIndexed { idx, seg ->
                                    val target = File(accum, seg)
                                    accum = target
                                    Icon(Icons.Default.ChevronRight, contentDescription = null, tint = tokens.muted, modifier = Modifier.size(16.dp))
                                    PillChip(
                                        label = seg,
                                        active = idx == segments.lastIndex,
                                        tokens = tokens,
                                        borderColor = borderColor,
                                        onClick = { route = r.copy(dir = target); selectedPaths = emptySet() },
                                    )
                                }
                            }
                        }

                        // Sort pills
                        SortRow(
                            sortKey = sortKey,
                            sortAsc = sortAsc,
                            count = folderEntries.size,
                            tokens = tokens,
                            borderColor = borderColor,
                            onChangeSort = { key ->
                                if (sortKey == key) sortAsc = !sortAsc else {
                                    sortKey = key
                                    sortAsc = key == "name"
                                }
                            },
                        )

                        val sorted = remember(folderEntries, sortKey, sortAsc) { sortEntries(folderEntries) }
                        if (sorted.isEmpty()) {
                            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                                Text(
                                    if (hasAllFilesAccess) "This folder is empty."
                                    else "Grant All Files Access in Settings to view all folders.",
                                    fontSize = 13.sp,
                                    color = tokens.muted,
                                )
                            }
                        } else {
                            LazyColumn(
                                modifier = Modifier.weight(1f),
                                contentPadding = PaddingValues(bottom = 110.dp),
                                verticalArrangement = Arrangement.spacedBy(7.dp),
                            ) {
                                items(sorted, key = { it.path }) { item ->
                                    FileRowCard(
                                        item = item,
                                        selected = item.path in selectedPaths,
                                        tokens = tokens,
                                        border = glassBorder,
                                        onToggleSelect = { toggleSelect(item.path) },
                                        onOpen = {
                                            if (item.isDir) {
                                                route = r.copy(dir = File(item.path))
                                                selectedPaths = emptySet()
                                            } else {
                                                val err = FileActions.openFile(activity, item.path, item.name)
                                                if (err != null) Toast.makeText(activity, err, Toast.LENGTH_LONG).show()
                                            }
                                        },
                                        onRename = { renameTarget = item; renameInput = item.name },
                                        onDelete = { deleteTarget = item },
                                    )
                                }
                            }
                        }
                    }

                    is FilesRoute.Category -> {
                        SortRow(
                            sortKey = sortKey,
                            sortAsc = sortAsc,
                            count = categoryEntries.size,
                            tokens = tokens,
                            borderColor = borderColor,
                            onChangeSort = { key ->
                                if (sortKey == key) sortAsc = !sortAsc else {
                                    sortKey = key
                                    sortAsc = key == "name"
                                }
                            },
                        )
                        val sorted = remember(categoryEntries, sortKey, sortAsc) { sortEntries(categoryEntries) }
                        if (sorted.isEmpty()) {
                            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                                Text("No ${r.title.lowercase(Locale.US)} found yet.", fontSize = 13.sp, color = tokens.muted)
                            }
                        } else {
                            LazyColumn(
                                modifier = Modifier.weight(1f),
                                contentPadding = PaddingValues(bottom = 110.dp),
                                verticalArrangement = Arrangement.spacedBy(7.dp),
                            ) {
                                items(sorted, key = { it.path }) { item ->
                                    FileRowCard(
                                        item = item,
                                        selected = item.path in selectedPaths,
                                        tokens = tokens,
                                        border = glassBorder,
                                        onToggleSelect = { toggleSelect(item.path) },
                                        onOpen = {
                                            val err = FileActions.openFile(activity, item.path, item.name)
                                            if (err != null) Toast.makeText(activity, err, Toast.LENGTH_LONG).show()
                                        },
                                        onRename = { renameTarget = item; renameInput = item.name },
                                        onDelete = { deleteTarget = item },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        // Floating pill selection send bar above bottom capsule nav
        AnimatedVisibility(
            visible = selectedPaths.isNotEmpty(),
            enter = fadeIn() + slideInVertically { it },
            exit = fadeOut() + slideOutVertically { it },
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 86.dp),
        ) {
            FloatingSelectionPill(
                count = selectedPaths.size,
                tokens = tokens,
                borderColor = borderColor,
                onClear = { selectedPaths = emptySet() },
                sendEnabled = peers.isNotEmpty(),
                onSend = {
                    val paths = selectedPaths.toList()
                    selectedPaths = emptySet()
                    onSendPaths(paths)
                },
            )
        }
    }
    }
}

@Composable
private fun SectionHeader(title: String, tokens: PaletteTokens) {
    Text(
        title,
        fontSize = 13.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.2.sp,
        color = tokens.muted,
        modifier = Modifier.padding(horizontal = 4.dp),
    )
}

@Composable
private fun SortRow(
    sortKey: String,
    sortAsc: Boolean,
    count: Int,
    tokens: PaletteTokens,
    borderColor: Color,
    onChangeSort: (String) -> Unit,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
    ) {
        Text("$count item(s)", fontSize = 11.sp, color = tokens.muted, modifier = Modifier.padding(end = 4.dp))
        listOf("name" to "Name", "size" to "Size", "newest" to "Date").forEach { (id, label) ->
            val active = sortKey == id
            PillChip(
                label = if (active) "$label ${if (sortAsc) "↑" else "↓"}" else label,
                active = active,
                tokens = tokens,
                borderColor = borderColor,
                onClick = { onChangeSort(id) },
            )
        }
    }
}

@Composable
private fun RecentFileCard(
    item: FileEntryItem,
    selected: Boolean,
    tokens: PaletteTokens,
    border: BorderStroke,
    onToggleSelect: () -> Unit,
    onOpen: () -> Unit,
) {
    val vis = categoryVisual(item.category, tokens.accent)
    Surface(
        shape = RoundedCornerShape(20.dp),
        color = if (selected) tokens.accent.copy(alpha = 0.16f) else tokens.contentBg.copy(alpha = 0.72f),
        contentColor = tokens.text,
        border = if (selected) BorderStroke(1.5.dp, tokens.accent) else border,
        modifier = Modifier
            .width(122.dp)
            .clip(RoundedCornerShape(20.dp))
            .clickable(onClick = onOpen),
    ) {
        Column(modifier = Modifier.padding(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(82.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(vis.tint.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                if (item.category == "Images") {
                    val bmp by produceState<Bitmap?>(initialValue = null, key1 = item.path) {
                        value = FileActions.loadThumbnail(item.path, maxDim = 260)
                    }
                    val img = bmp
                    if (img != null) {
                        Image(
                            bitmap = img.asImageBitmap(),
                            contentDescription = item.name,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize(),
                        )
                    } else {
                        Icon(vis.icon, contentDescription = null, tint = vis.tint, modifier = Modifier.size(30.dp))
                    }
                } else {
                    Icon(vis.icon, contentDescription = null, tint = vis.tint, modifier = Modifier.size(30.dp))
                }
                // Corner select pill
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(5.dp)
                        .size(22.dp)
                        .clip(CircleShape)
                        .background(if (selected) tokens.accent else Color.Black.copy(alpha = 0.45f))
                        .clickable(onClick = onToggleSelect),
                ) {
                    if (selected) {
                        Icon(Icons.Default.Check, contentDescription = "Selected", tint = tokens.accentInk, modifier = Modifier.size(14.dp))
                    }
                }
            }
            Text(
                item.name,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                "${FileActions.formatBytes(item.size)} · ${MediaQuery.relativeTime(item.modifiedSecs)}",
                fontSize = 9.5.sp,
                color = tokens.muted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun FileRowCard(
    item: FileEntryItem,
    selected: Boolean,
    tokens: PaletteTokens,
    border: BorderStroke,
    subtitleExtra: String? = null,
    onToggleSelect: () -> Unit,
    onOpen: () -> Unit,
    onRename: () -> Unit,
    onDelete: () -> Unit,
) {
    val vis = categoryVisual(item.category, tokens.accent)
    Surface(
        shape = RoundedCornerShape(18.dp),
        color = if (selected) tokens.accent.copy(alpha = 0.16f) else tokens.contentBg.copy(alpha = 0.72f),
        contentColor = tokens.text,
        border = if (selected) BorderStroke(1.2.dp, tokens.accent) else border,
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .clickable(onClick = onOpen),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 9.dp),
        ) {
            if (!item.isDir) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .size(22.dp)
                        .clip(CircleShape)
                        .background(if (selected) tokens.accent else tokens.windowBg.copy(alpha = 0.55f))
                        .clickable(onClick = onToggleSelect),
                ) {
                    if (selected) {
                        Icon(Icons.Default.Check, contentDescription = "Selected", tint = tokens.accentInk, modifier = Modifier.size(14.dp))
                    }
                }
            } else {
                Spacer(Modifier.width(4.dp))
            }

            // Thumbnail or category icon badge
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(13.dp))
                    .background(vis.tint.copy(alpha = 0.16f)),
            ) {
                if (!item.isDir && item.category == "Images") {
                    val bmp by produceState<Bitmap?>(initialValue = null, key1 = item.path) {
                        value = FileActions.loadThumbnail(item.path, maxDim = 128)
                    }
                    val img = bmp
                    if (img != null) {
                        Image(
                            bitmap = img.asImageBitmap(),
                            contentDescription = item.name,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize(),
                        )
                    } else {
                        Icon(vis.icon, contentDescription = null, tint = vis.tint, modifier = Modifier.size(22.dp))
                    }
                } else {
                    Icon(vis.icon, contentDescription = null, tint = vis.tint, modifier = Modifier.size(22.dp))
                }
            }

            Column(Modifier.weight(1f)) {
                Text(
                    item.name,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 13.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                val meta = if (item.isDir) {
                    "Folder${subtitleExtra?.let { " · $it" } ?: ""}"
                } else {
                    val rel = MediaQuery.relativeTime(item.modifiedSecs)
                    "${FileActions.formatBytes(item.size)}${if (rel.isNotEmpty()) " · $rel" else ""}${subtitleExtra?.let { " · $it" } ?: ""}"
                }
                Text(meta, fontSize = 11.sp, color = tokens.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }

            IconButton(modifier = Modifier.size(30.dp), onClick = onRename) {
                Icon(Icons.Default.Edit, contentDescription = "Rename", tint = tokens.muted, modifier = Modifier.size(16.dp))
            }
            IconButton(modifier = Modifier.size(30.dp), onClick = onDelete) {
                Icon(Icons.Default.DeleteOutline, contentDescription = "Delete", tint = tokens.muted, modifier = Modifier.size(17.dp))
            }
        }
    }
}
