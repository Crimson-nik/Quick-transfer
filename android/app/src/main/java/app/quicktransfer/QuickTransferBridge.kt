package app.quicktransfer

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Thin Kotlin wrapper over the pure Rust `libtransfer_ffi.so` TLS 1.3 engine.
 * Every call returns a JSON envelope: {"ok": true, "data": ...} or {"ok": false, "error": "..."}.
 */
object QuickTransferBridge {
    init {
        System.loadLibrary("transfer_ffi")
    }

    external fun nativeStart(displayName: String, vaultDir: String): String
    external fun nativeGetQr(): String
    external fun nativeGetLocalIps(): String
    external fun nativeListDiscovered(): String
    external fun nativeScanNetwork(): String
    external fun nativeRequestPair(addr: String, expectedFp: String): String
    external fun nativePollPairStatus(addr: String, pinnedFp: String, requestId: String): String
    external fun nativeListPendingPairs(): String
    external fun nativeRespondPair(requestId: String, accept: Boolean): String
    external fun nativePairManual(addr: String, pin: String): String
    external fun nativePairUri(uri: String): String
    external fun nativeListPeers(): String
    external fun nativeListMessages(peerId: String): String
    external fun nativeSendMessage(peerId: String, text: String): String
    external fun nativeSendFile(peerId: String, filePath: String): String
    external fun nativeSaveAs(msgId: String, destPath: String, moveOut: Boolean): String
    external fun nativeDoctor(): String
    external fun nativePollTransferProgress(): String
    external fun nativeCheckPeerOnline(peerId: String): String
    external fun nativeForgetPeer(peerId: String): String
    external fun nativeCategoryFolder(filename: String): String
    external fun nativeCancelTransfer(jobId: String): String
    external fun nativeListJobs(): String
    external fun nativeSendClipboardText(peerId: String, text: String): String
    external fun nativeSetConflictPolicy(policy: String): String
    external fun nativeSearchFiles(rootDir: String, query: String, maxResults: Int, category: String): String

    suspend fun start(displayName: String, vaultDir: String): String =
        withContext(Dispatchers.IO) { nativeStart(displayName, vaultDir) }

    suspend fun getQr(): String = withContext(Dispatchers.IO) { nativeGetQr() }

    suspend fun getLocalIps(): String = withContext(Dispatchers.IO) { nativeGetLocalIps() }

    suspend fun listDiscovered(): String = withContext(Dispatchers.IO) { nativeListDiscovered() }

    suspend fun scanNetwork(): String = withContext(Dispatchers.IO) { nativeScanNetwork() }

    suspend fun requestPair(addr: String, expectedFp: String = ""): String =
        withContext(Dispatchers.IO) { nativeRequestPair(addr, expectedFp) }

    suspend fun pollPairStatus(addr: String, pinnedFp: String, requestId: String): String =
        withContext(Dispatchers.IO) { nativePollPairStatus(addr, pinnedFp, requestId) }

    suspend fun listPendingPairs(): String = withContext(Dispatchers.IO) { nativeListPendingPairs() }

    suspend fun respondPair(requestId: String, accept: Boolean): String =
        withContext(Dispatchers.IO) { nativeRespondPair(requestId, accept) }

    suspend fun pairManual(addr: String, pin: String): String =
        withContext(Dispatchers.IO) { nativePairManual(addr, pin) }

    suspend fun pairUri(uri: String): String =
        withContext(Dispatchers.IO) { nativePairUri(uri) }

    suspend fun listPeers(): String = withContext(Dispatchers.IO) { nativeListPeers() }

    suspend fun listMessages(peerId: String): String =
        withContext(Dispatchers.IO) { nativeListMessages(peerId) }

    suspend fun sendMessage(peerId: String, text: String): String =
        withContext(Dispatchers.IO) { nativeSendMessage(peerId, text) }

    suspend fun sendFile(peerId: String, filePath: String): String =
        withContext(Dispatchers.IO) { nativeSendFile(peerId, filePath) }

    suspend fun saveAs(msgId: String, destPath: String, moveOut: Boolean): String =
        withContext(Dispatchers.IO) { nativeSaveAs(msgId, destPath, moveOut) }

    suspend fun doctor(): String = withContext(Dispatchers.IO) { nativeDoctor() }

    suspend fun pollTransferProgress(): String =
        withContext(Dispatchers.IO) { nativePollTransferProgress() }

    suspend fun checkPeerOnline(peerId: String): String =
        withContext(Dispatchers.IO) { nativeCheckPeerOnline(peerId) }

    suspend fun forgetPeer(peerId: String): String =
        withContext(Dispatchers.IO) { nativeForgetPeer(peerId) }

    suspend fun categoryFolder(filename: String): String =
        withContext(Dispatchers.IO) { nativeCategoryFolder(filename) }

    suspend fun cancelTransfer(jobId: String): String =
        withContext(Dispatchers.IO) { nativeCancelTransfer(jobId) }

    suspend fun listJobs(): String =
        withContext(Dispatchers.IO) { nativeListJobs() }

    suspend fun sendClipboardText(peerId: String, text: String): String =
        withContext(Dispatchers.IO) { nativeSendClipboardText(peerId, text) }

    suspend fun setConflictPolicy(policy: String): String =
        withContext(Dispatchers.IO) { nativeSetConflictPolicy(policy) }

    suspend fun searchFiles(rootDir: String, query: String, maxResults: Int = 80, category: String = "all"): String =
        withContext(Dispatchers.IO) { nativeSearchFiles(rootDir, query, maxResults, category) }
}
