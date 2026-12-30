package app.quicktransfer

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat

/**
 * Foreground Service keeping Wi-Fi multicast, TLS 1.3 receiver, and chunked resumable
 * transfers alive when the screen locks or Android enters Doze mode.
 */
class QuickTransferService : Service() {
    private var wifiLock: WifiManager.WifiLock? = null
    private var multicastLock: WifiManager.MulticastLock? = null
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onCreate() {
        super.onCreate()
        createChannel()
        startForeground(NOTIF_ID, buildNotification("Ready to send & receive on Wi-Fi"))
        acquireLocks()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            releaseLocks()
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return START_NOT_STICKY
        }
        val customText = intent?.getStringExtra(EXTRA_STATUS)
        val progressPct = intent?.getIntExtra(EXTRA_PROGRESS, -1) ?: -1
        if (!customText.isNullOrBlank()) {
            val mgr = getSystemService(NotificationManager::class.java)
            mgr?.notify(NOTIF_ID, buildNotification(customText, progressPct))
            // Refresh wake lock safely during active transfers / downloads
            if (wakeLock?.isHeld == false) {
                runCatching { wakeLock?.acquire(60 * 60 * 1000L) }
            }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        releaseLocks()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun acquireLocks() {
        val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
        if (wm != null) {
            multicastLock = wm.createMulticastLock("quicktransfer:mdns").apply {
                setReferenceCounted(false)
                acquire()
            }
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                @Suppress("DEPRECATION")
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            wifiLock = wm.createWifiLock(mode, "quicktransfer:wifi").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
        val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager
        wakeLock = pm?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "quicktransfer:cpu")?.apply {
            setReferenceCounted(false)
            acquire(60 * 60 * 1000L)
        }
    }

    private fun releaseLocks() {
        runCatching { multicastLock?.takeIf { it.isHeld }?.release() }
        runCatching { wifiLock?.takeIf { it.isHeld }?.release() }
        runCatching { wakeLock?.takeIf { it.isHeld }?.release() }
    }

    private fun createChannel() {
        val mgr = getSystemService(NotificationManager::class.java) ?: return
        val ch = NotificationChannel(
            CHANNEL_ID,
            "QuickTransfer Service",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Keeps encrypted Wi-Fi file transfers active in the background."
        }
        mgr.createNotificationChannel(ch)
    }

    private fun buildNotification(text: String, progressPct: Int = -1): Notification {
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = PendingIntent.getService(
            this,
            1,
            Intent(this, QuickTransferService::class.java).apply { action = ACTION_STOP },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle("QuickTransfer")
            .setContentText(text)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentIntent(openIntent)
            .addAction(0, "Stop", stopIntent)
            .setOnlyAlertOnce(true)
            .setOngoing(true)
        if (progressPct in 0..100) {
            builder.setProgress(100, progressPct, false)
        }
        return builder.build()
    }

    companion object {
        private const val CHANNEL_ID = "quicktransfer_bg"
        private const val NOTIF_ID = 53318
        private const val ACTION_STOP = "app.quicktransfer.STOP_SERVICE"
        private const val EXTRA_STATUS = "status_text"
        private const val EXTRA_PROGRESS = "progress_pct"

        fun ensureRunning(context: Context) {
            runCatching {
                ContextCompat.startForegroundService(
                    context.applicationContext,
                    Intent(context.applicationContext, QuickTransferService::class.java),
                )
            }
        }

        fun updateStatus(context: Context, text: String, progressPct: Int = -1) {
            runCatching {
                val intent = Intent(context.applicationContext, QuickTransferService::class.java).apply {
                    putExtra(EXTRA_STATUS, text)
                    putExtra(EXTRA_PROGRESS, progressPct)
                }
                context.applicationContext.startService(intent)
            }
        }
    }
}
