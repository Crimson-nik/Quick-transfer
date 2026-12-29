package app.quicktransfer.util

import android.content.Context
import android.os.Environment
import android.os.StatFs
import android.provider.MediaStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

data class StorageVolumeInfo(
    val id: String,
    val label: String,
    val root: File,
    val totalBytes: Long,
    val freeBytes: Long,
    val isRemovable: Boolean,
) {
    val usedBytes: Long get() = (totalBytes - freeBytes).coerceAtLeast(0L)
    val usedFraction: Float
        get() = if (totalBytes > 0L) (usedBytes.toFloat() / totalBytes.toFloat()).coerceIn(0f, 1f) else 0f
}

data class ShortcutItem(
    val id: String,
    val label: String,
    val subtitle: String,
    val dir: File,
    val category: String,
)

data class FileEntryItem(
    val path: String,
    val name: String,
    val isDir: Boolean,
    val size: Long,
    val modifiedSecs: Long,
    val category: String,
    val parentPath: String,
)

object MediaQuery {
    private val imageExts = setOf("jpg", "jpeg", "png", "webp", "gif", "bmp", "heic", "heif", "avif")
    private val videoExts = setOf("mp4", "mkv", "mov", "avi", "webm", "3gp", "m4v")
    private val audioExts = setOf("mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "amr")
    private val docExts = setOf("pdf", "doc", "docx", "txt", "md", "markdown", "csv", "xls", "xlsx", "ppt", "pptx", "rtf", "json", "xml", "toml", "log")
    private val archiveExts = setOf("zip", "rar", "7z", "tar", "gz", "bz2", "xz")
    private val apkExts = setOf("apk", "xapk", "apks")

    fun classifyCategory(name: String, isDir: Boolean): String {
        if (isDir) return "Folder"
        val ext = name.substringAfterLast('.', "").lowercase(Locale.US)
        return when (ext) {
            in imageExts -> "Images"
            in videoExts -> "Videos"
            in audioExts -> "Audio"
            in docExts -> "Documents"
            in archiveExts -> "Archives"
            in apkExts -> "Apps"
            else -> "Other"
        }
    }

    fun relativeTime(unixSecs: Long): String {
        if (unixSecs <= 0L) return ""
        val now = System.currentTimeMillis() / 1000L
        val diff = (now - unixSecs).coerceAtLeast(0L)
        return when {
            diff < 60L -> "Just now"
            diff < 3600L -> "${diff / 60L}m ago"
            diff < 86400L -> "${diff / 3600L}h ago"
            diff < 172800L -> "Yesterday"
            else -> runCatching {
                SimpleDateFormat("MMM d", Locale.US).format(Date(unixSecs * 1000L))
            }.getOrDefault("")
        }
    }

    private fun statVolume(id: String, label: String, root: File, isRemovable: Boolean): StorageVolumeInfo? =
        runCatching {
            val sf = StatFs(root.absolutePath)
            StorageVolumeInfo(
                id = id,
                label = label,
                root = root,
                totalBytes = sf.totalBytes,
                freeBytes = sf.availableBytes,
                isRemovable = isRemovable,
            )
        }.getOrNull()

    fun detectStorageVolumes(context: Context): List<StorageVolumeInfo> {
        val primary = Environment.getExternalStorageDirectory()
        val seen = linkedSetOf<String>()
        val result = mutableListOf<StorageVolumeInfo>()

        statVolume("internal", "Internal storage", primary, false)?.let {
            seen.add(primary.absolutePath)
            result.add(it)
        }

        runCatching {
            val dirs = context.getExternalFilesDirs(null)
            var sdIndex = 1
            for (d in dirs) {
                if (d == null) continue
                // /storage/<VOL>/Android/data/<pkg>/files -> 4 parents up is /storage/<VOL>
                val volRoot = d.parentFile?.parentFile?.parentFile?.parentFile ?: continue
                val abs = volRoot.absolutePath
                if (abs in seen || !volRoot.exists() || !volRoot.canRead()) continue
                seen.add(abs)
                val label = if (sdIndex == 1) "SD card" else "External $sdIndex"
                statVolume("sd_$sdIndex", label, volRoot, true)?.let {
                    result.add(it)
                    sdIndex++
                }
            }
        }
        return result
    }

    private fun firstExisting(root: File, vararg relPaths: String): File? =
        relPaths.asSequence().map { File(root, it) }.firstOrNull { it.exists() && it.isDirectory }

    fun detectShortcuts(vaultDir: String): List<ShortcutItem> {
        val root = Environment.getExternalStorageDirectory()
        val dl = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
        val qtSaved = File(dl, "QuickTransfer")
        val vault = File(vaultDir)

        val candidates = listOf(
            "wa_img" to (Triple("WhatsApp Images", "Photos & memes", "Images") to firstExisting(
                root,
                "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images",
                "WhatsApp/Media/WhatsApp Images",
            )),
            "wa_vid" to (Triple("WhatsApp Video", "Videos & clips", "Videos") to firstExisting(
                root,
                "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Video",
                "WhatsApp/Media/WhatsApp Video",
            )),
            "wa_doc" to (Triple("WhatsApp Docs", "PDFs & files", "Documents") to firstExisting(
                root,
                "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Documents",
                "WhatsApp/Media/WhatsApp Documents",
            )),
            "wa_aud" to (Triple("WhatsApp Audio", "Music & voice", "Audio") to firstExisting(
                root,
                "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Audio",
                "WhatsApp/Media/WhatsApp Audio",
                "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Voice Notes",
            )),
            "wab_img" to (Triple("WA Business", "Business images", "Images") to firstExisting(
                root,
                "Android/media/com.whatsapp.w4b/WhatsApp Business/Media/WhatsApp Business Images",
                "WhatsApp Business/Media/WhatsApp Business Images",
            )),
            "camera" to (Triple("Camera", "DCIM photos", "Images") to firstExisting(root, "DCIM/Camera")),
            "screenshots" to (Triple("Screenshots", "Screen captures", "Images") to firstExisting(
                root,
                "DCIM/Screenshots",
                "Pictures/Screenshots",
            )),
            "telegram" to (Triple("Telegram", "Saved media", "Images") to firstExisting(
                root,
                "Android/media/org.telegram.messenger/Telegram/Telegram Images",
                "Pictures/Telegram",
                "Download/Telegram",
                "Telegram/Telegram Images",
            )),
            "downloads" to (Triple("Downloads", "Browser & apps", "Folder") to dl),
            "qt_saved" to (Triple("QT Saved", "Downloads/QuickTransfer", "Folder") to qtSaved),
            "vault" to (Triple("App Vault", "Received inside app", "Folder") to vault),
        )

        return candidates.mapNotNull { (id, pair) ->
            val (meta, dir) = pair
            if (dir == null) return@mapNotNull null
            ShortcutItem(
                id = id,
                label = meta.first,
                subtitle = meta.second,
                dir = dir,
                category = meta.third,
            )
        }
    }

    suspend fun queryRecentFiles(
        context: Context,
        vaultDir: String,
        limit: Int = 24,
    ): List<FileEntryItem> = withContext(Dispatchers.IO) {
        val fromMedia = queryMediaStore(context, categoryFilter = "all", limit = limit * 2)
        if (fromMedia.isNotEmpty()) {
            return@withContext fromMedia.take(limit)
        }
        // Fallback when MediaStore returns empty (e.g. fresh permission grant)
        val scanDirs = listOfNotNull(
            File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "QuickTransfer"),
            Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
            File(vaultDir),
            File(Environment.getExternalStorageDirectory(), "DCIM/Camera"),
        )
        scanDirs.flatMap { dir ->
            runCatching {
                dir.listFiles()
                    ?.filter { it.isFile && !it.name.startsWith(".") }
                    ?.map { toEntry(it) }
                    .orEmpty()
            }.getOrDefault(emptyList())
        }
            .distinctBy { it.path }
            .sortedByDescending { it.modifiedSecs }
            .take(limit)
    }

    suspend fun queryCategoryFiles(
        context: Context,
        categoryId: String,
        vaultDir: String,
        limit: Int = 250,
    ): List<FileEntryItem> = withContext(Dispatchers.IO) {
        when (categoryId) {
            "downloads" -> listFolderEntries(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS))
                .filter { !it.isDir }
                .sortedByDescending { it.modifiedSecs }
            "qt_saved" -> {
                val root = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "QuickTransfer")
                root.walkTopDown().maxDepth(3)
                    .filter { it.isFile && !it.name.startsWith(".") }
                    .map { toEntry(it) }
                    .sortedByDescending { it.modifiedSecs }
                    .take(limit)
                    .toList()
            }
            "vault" -> {
                val root = File(vaultDir)
                root.walkTopDown().maxDepth(3)
                    .filter { it.isFile && !it.name.startsWith(".") }
                    .map { toEntry(it) }
                    .sortedByDescending { it.modifiedSecs }
                    .take(limit)
                    .toList()
            }
            else -> queryMediaStore(context, categoryId, limit)
        }
    }

    fun listFolderEntries(dir: File): List<FileEntryItem> = runCatching {
        dir.listFiles()
            ?.filter { !it.name.startsWith(".") }
            ?.map { toEntry(it) }
            .orEmpty()
    }.getOrDefault(emptyList())

    fun toEntry(file: File): FileEntryItem {
        val isDir = file.isDirectory
        val name = file.name.ifBlank { file.absolutePath }
        return FileEntryItem(
            path = file.absolutePath,
            name = name,
            isDir = isDir,
            size = if (isDir) 0L else file.length(),
            modifiedSecs = file.lastModified() / 1000L,
            category = classifyCategory(name, isDir),
            parentPath = file.parent ?: "",
        )
    }

    @Suppress("DEPRECATION")
    private fun queryMediaStore(
        context: Context,
        categoryFilter: String,
        limit: Int,
    ): List<FileEntryItem> = runCatching {
        val uri = MediaStore.Files.getContentUri("external")
        val projection = arrayOf(
            MediaStore.Files.FileColumns.DATA,
            MediaStore.Files.FileColumns.DISPLAY_NAME,
            MediaStore.Files.FileColumns.SIZE,
            MediaStore.Files.FileColumns.DATE_MODIFIED,
        )
        val sort = "${MediaStore.Files.FileColumns.DATE_MODIFIED} DESC"
        val items = mutableListOf<FileEntryItem>()
        context.contentResolver.query(uri, projection, null, null, sort)?.use { cursor ->
            val dataIdx = cursor.getColumnIndex(MediaStore.Files.FileColumns.DATA)
            val nameIdx = cursor.getColumnIndex(MediaStore.Files.FileColumns.DISPLAY_NAME)
            val sizeIdx = cursor.getColumnIndex(MediaStore.Files.FileColumns.SIZE)
            val modIdx = cursor.getColumnIndex(MediaStore.Files.FileColumns.DATE_MODIFIED)

            while (cursor.moveToNext() && items.size < limit) {
                val path = if (dataIdx >= 0) cursor.getString(dataIdx) else null
                if (path.isNullOrBlank()) continue
                if (path.contains("/.thumbnails/") || path.contains("/Android/data/") || path.contains("/Android/obb/")) continue
                val fileName = (if (nameIdx >= 0) cursor.getString(nameIdx) else null)
                    ?.takeIf { it.isNotBlank() }
                    ?: path.substringAfterLast('/')
                if (fileName.startsWith(".") || fileName == ".nomedia") continue

                val size = if (sizeIdx >= 0) cursor.getLong(sizeIdx) else 0L
                if (size <= 0L) continue
                val cat = classifyCategory(fileName, isDir = false)
                val matches = when (categoryFilter) {
                    "all" -> true
                    "images" -> cat == "Images"
                    "videos" -> cat == "Videos"
                    "audio" -> cat == "Audio"
                    "documents" -> cat == "Documents"
                    "archives" -> cat == "Archives"
                    "apks" -> cat == "Apps"
                    else -> cat.equals(categoryFilter, ignoreCase = true)
                }
                if (!matches) continue

                val modSecs = if (modIdx >= 0) cursor.getLong(modIdx) else 0L
                val file = File(path)
                if (!file.exists()) continue
                items.add(
                    FileEntryItem(
                        path = path,
                        name = fileName,
                        isDir = false,
                        size = size,
                        modifiedSecs = modSecs,
                        category = cat,
                        parentPath = file.parent ?: "",
                    ),
                )
            }
        }
        items
    }.getOrDefault(emptyList())
}
