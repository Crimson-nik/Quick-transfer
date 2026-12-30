package app.quicktransfer.util

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.widget.Toast
import app.quicktransfer.QuickTransferBridge
import app.quicktransfer.QuickTransferService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import org.json.JSONObject

/**
 * Process-scoped background transfer coordinator so large file sends continue running
 * safely even when the user minimizes the app, reads messages, or locks the screen.
 */
object BackgroundTransferManager {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val mainHandler = Handler(Looper.getMainLooper())

    private fun toast(context: Context, msg: String, long: Boolean = false) {
        mainHandler.post {
            Toast.makeText(
                context.applicationContext,
                msg,
                if (long) Toast.LENGTH_LONG else Toast.LENGTH_SHORT,
            ).show()
        }
    }

    fun sendPaths(
        context: Context,
        peerId: String,
        peerName: String,
        paths: List<String>,
        onFinished: ((okCount: Int, total: Int) -> Unit)? = null,
    ) {
        if (paths.isEmpty()) return
        val appCtx = context.applicationContext
        QuickTransferService.ensureRunning(appCtx)
        toast(appCtx, "Sending ${paths.size} item(s) to $peerName in background…")
        scope.launch {
            var okCount = 0
            for (fp in paths) {
                val res = QuickTransferBridge.sendFile(peerId, fp)
                if (runCatching { JSONObject(res).optBoolean("ok") }.getOrDefault(false)) {
                    okCount++
                }
            }
            val msg = if (okCount == paths.size) {
                "Sent $okCount item(s) to $peerName!"
            } else {
                "Sent $okCount of ${paths.size} item(s) to $peerName"
            }
            toast(appCtx, msg, long = okCount < paths.size)
            mainHandler.post { onFinished?.invoke(okCount, paths.size) }
        }
    }

    fun sendUris(
        context: Context,
        peerId: String,
        peerName: String,
        uris: List<Uri>,
        hasAllFilesAccess: Boolean,
        onFinished: ((okCount: Int, total: Int) -> Unit)? = null,
    ) {
        if (uris.isEmpty()) return
        val appCtx = context.applicationContext
        QuickTransferService.ensureRunning(appCtx)
        toast(appCtx, "Sending ${uris.size} file(s) to $peerName in background…")
        scope.launch {
            var okCount = 0
            for (u in uris) {
                val resolved = FileActions.resolveUriForSend(appCtx, u, hasAllFilesAccess) ?: continue
                val (file, isTemp) = resolved
                try {
                    val res = QuickTransferBridge.sendFile(peerId, file.absolutePath)
                    if (runCatching { JSONObject(res).optBoolean("ok") }.getOrDefault(false)) {
                        okCount++
                    }
                } finally {
                    if (isTemp) file.delete()
                }
            }
            val msg = if (okCount == uris.size) {
                "Sent $okCount file(s) to $peerName!"
            } else {
                "Sent $okCount of ${uris.size} file(s) to $peerName"
            }
            toast(appCtx, msg, long = okCount < uris.size)
            mainHandler.post { onFinished?.invoke(okCount, uris.size) }
        }
    }
}
