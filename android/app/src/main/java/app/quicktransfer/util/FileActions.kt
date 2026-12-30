package app.quicktransfer.util

import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

sealed class ClipboardPayload {
    data class Uris(val uris: List<Uri>) : ClipboardPayload()
    data class Text(val text: String) : ClipboardPayload()
    data object Empty : ClipboardPayload()
}

object FileActions {
    /**
     * Reads images/screenshots/files first (Samsung One UI & Android 12+ place screenshots on
     * the clipboard as content:// image URIs with empty coerceToText()), then falls back to text.
     */
    fun readClipboardPayload(context: Context): ClipboardPayload {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
            ?: return ClipboardPayload.Empty
        val clip = runCatching { cm.primaryClip }.getOrNull() ?: return ClipboardPayload.Empty
        val uris = mutableListOf<Uri>()
        for (i in 0 until clip.itemCount) {
            val u = clip.getItemAt(i)?.uri
            if (u != null) uris.add(u)
        }
        if (uris.isNotEmpty()) return ClipboardPayload.Uris(uris)

        val parts = mutableListOf<String>()
        for (i in 0 until clip.itemCount) {
            val t = clip.getItemAt(i)?.coerceToText(context)?.toString()?.trim().orEmpty()
            if (t.isNotEmpty()) parts.add(t)
        }
        return if (parts.isNotEmpty()) ClipboardPayload.Text(parts.joinToString("\n")) else ClipboardPayload.Empty
    }
    fun formatBytes(bytes: Long): String {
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

    fun formatSpeed(bps: Double): String {
        val kb = bps / 1024.0
        val mb = kb / 1024.0
        return when {
            mb >= 1.0 -> String.format(Locale.US, "%.1f MB/s", mb)
            kb >= 1.0 -> String.format(Locale.US, "%.0f KB/s", kb)
            else -> String.format(Locale.US, "%.0f B/s", bps.coerceAtLeast(0.0))
        }
    }

    fun formatClock(unixSecs: Long): String {
        if (unixSecs <= 0L) return ""
        return runCatching {
            SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(unixSecs * 1000L))
        }.getOrDefault("")
    }

    fun guessMime(filename: String): String {
        val ext = filename.substringAfterLast('.', "").lowercase(Locale.US)
        return when (ext) {
            "md", "markdown", "txt", "log", "csv", "toml", "json", "xml", "rs", "kt", "js", "py" -> "text/plain"
            "jpg", "jpeg" -> "image/jpeg"
            "bmp" -> "image/bmp"
            "png" -> "image/png"
            "webp" -> "image/webp"
            "gif" -> "image/gif"
            "mp4" -> "video/mp4"
            "mkv" -> "video/x-matroska"
            "pdf" -> "application/pdf"
            "zip" -> "application/zip"
            "apk" -> "application/vnd.android.package-archive"
            else -> MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"
        }
    }

    /**
     * Resolves a direct filesystem path for primary external storage URIs when All Files Access
     * is active, avoiding copying multi-GB videos into cacheDir.
     */
    fun tryResolveDirectPath(context: Context, uri: Uri): File? = runCatching {
        if (uri.scheme == "file") {
            val f = File(uri.path ?: return null)
            return if (f.exists() && f.canRead()) f else null
        }
        if (DocumentsContract.isDocumentUri(context, uri) &&
            uri.authority == "com.android.externalstorage.documents"
        ) {
            val docId = DocumentsContract.getDocumentId(uri)
            val parts = docId.split(":", limit = 2)
            if (parts.size == 2 && parts[0].equals("primary", ignoreCase = true)) {
                val f = File(Environment.getExternalStorageDirectory(), parts[1])
                if (f.exists() && f.canRead()) return f
            }
        }
        null
    }.getOrNull()

    /**
     * Returns `(file, isTemp)` — callers MUST delete `file` in a `finally` block if `isTemp == true`.
     */
    fun resolveUriForSend(context: Context, uri: Uri, hasAllFiles: Boolean): Pair<File, Boolean>? {
        if (hasAllFiles) {
            tryResolveDirectPath(context, uri)?.let { return it to false }
        }
        return runCatching {
            val rawName = context.contentResolver.query(uri, null, null, null, null)?.use { c ->
                val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (c.moveToFirst() && idx >= 0) c.getString(idx) else null
            }
            val mime = context.contentResolver.getType(uri)
            val extFromMime = if (!mime.isNullOrBlank()) {
                MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)
            } else null
            val baseName = if (!rawName.isNullOrBlank()) {
                rawName
            } else if (mime?.startsWith("image/") == true) {
                "screenshot_${System.currentTimeMillis()}"
            } else {
                "shared_${System.currentTimeMillis()}"
            }
            val withExt = if (!baseName.contains('.') && !extFromMime.isNullOrBlank()) {
                "$baseName.$extFromMime"
            } else if (!baseName.contains('.') && mime?.startsWith("image/") == true) {
                "$baseName.png"
            } else {
                baseName
            }
            val safeName = withExt.replace(Regex("[\\\\/:*?\"<>|]"), "_")
            val out = File(context.cacheDir, safeName)
            context.contentResolver.openInputStream(uri)?.use { input ->
                FileOutputStream(out).use { output -> input.copyTo(output) }
            } ?: return null
            out to true
        }.getOrNull()
    }

    fun openFile(context: Context, path: String, filename: String): String? {
        val file = File(path)
        if (!file.exists()) {
            return "File not found: $filename"
        }
        return runCatching {
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, guessMime(filename))
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(Intent.createChooser(intent, "Open $filename").apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            })
            null
        }.getOrElse { "No app available to open $filename (${it.message ?: "error"})" }
    }

    suspend fun saveToPublicDownloads(
        context: Context,
        sourcePath: String,
        category: String,
        filename: String,
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val src = File(sourcePath)
            if (!src.exists()) error("File not found in app Vault: $filename")
            val mime = guessMime(filename)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val resolver = context.contentResolver
                val relPath = "${Environment.DIRECTORY_DOWNLOADS}/QuickTransfer/$category"
                val values = ContentValues().apply {
                    put(MediaStore.Downloads.DISPLAY_NAME, filename)
                    put(MediaStore.Downloads.MIME_TYPE, mime)
                    put(MediaStore.Downloads.RELATIVE_PATH, relPath)
                    put(MediaStore.Downloads.IS_PENDING, 1)
                }
                val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                    ?: error("Could not create entry in Downloads/$category")
                try {
                    resolver.openOutputStream(uri)?.use { out ->
                        src.inputStream().use { input -> input.copyTo(out) }
                    } ?: error("Could not write to Downloads/$category")
                    values.clear()
                    values.put(MediaStore.Downloads.IS_PENDING, 0)
                    resolver.update(uri, values, null, null)
                    "Saved to Downloads/QuickTransfer/$category/$filename"
                } catch (e: Exception) {
                    resolver.delete(uri, null, null)
                    throw e
                }
            } else {
                val dl = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
                val dir = File(File(dl, "QuickTransfer"), category).apply { mkdirs() }
                val dest = File(dir, filename)
                src.copyTo(dest, overwrite = true)
                MediaScannerConnection.scanFile(context, arrayOf(dest.absolutePath), arrayOf(mime), null)
                "Saved to Downloads/QuickTransfer/$category/$filename"
            }
        }
    }

    /** Memory-safe downsampled image thumbnail loader for Android chat bubbles. */
    suspend fun loadThumbnail(path: String, maxDim: Int = 420): Bitmap? = withContext(Dispatchers.IO) {
        runCatching {
            val file = File(path)
            if (!file.exists() || !file.isFile) return@runCatching null
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, bounds)
            var sample = 1
            while (bounds.outWidth / sample > maxDim || bounds.outHeight / sample > maxDim) {
                sample *= 2
            }
            BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
        }.getOrNull()
    }
}
