package app.quicktransfer.data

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
    val deliveryStatus: String = "delivered",
    val createdAt: Long = 0L,
)

data class TransferProgressState(
    val jobId: String,
    val peerId: String,
    val direction: String,
    val filename: String,
    val bytesDone: Long,
    val totalBytes: Long,
    val bytesPerSec: Double,
    val etaSecs: Long,
    val done: Boolean,
)

data class TransferJobItem(
    val jobId: String,
    val peerName: String,
    val direction: String,
    val relPath: String,
    val totalBytes: Long,
    val bytesVerified: Long,
    val status: String,
)
