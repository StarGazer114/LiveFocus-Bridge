package com.livefocus.bridge

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger

/**
 * Manages active Live Update sessions, throttles BLE-friendly updates, posts silent
 * transient bridge notifications for Mi Fitness to forward, and auto-cleans them from
 * the phone notification shade.
 */
object BridgeDispatcher {

    const val CHANNEL_ID = "lf1_bridge_channel"
    private const val MIN_UPDATE_INTERVAL_MS = 1500L

    private data class SessionState(
        val uid: Long,
        val srcPkg: String,
        var seq: Int,
        var lastTitle: String,
        var lastContent: String,
        var lastDesc: String,
        var lastProgress: Int?,
        var lastSentElapsedMs: Long,
    )

    private val sessions = ConcurrentHashMap<String, SessionState>()
    private val notifIdSeq = AtomicInteger(10000)
    private val mainHandler = Handler(Looper.getMainLooper())

    private val logs = CopyOnWriteArrayList<String>()
    @Volatile
    var onLogUpdated: (() -> Unit)? = null

    fun ensureChannel(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        if (nm.getNotificationChannel(CHANNEL_ID) != null) return
        val channel = NotificationChannel(
            CHANNEL_ID,
            context.getString(R.string.channel_bridge_name),
            NotificationManager.IMPORTANCE_DEFAULT,
        ).apply {
            description = context.getString(R.string.channel_bridge_desc)
            setSound(null, null)
            enableVibration(false)
            enableLights(false)
            setShowBadge(false)
        }
        nm.createNotificationChannel(channel)
    }

    fun getLogsSnapshot(): List<String> = logs.toList()

    fun activeSessionCount(): Int = sessions.size

    fun clearLogs() {
        logs.clear()
        mainHandler.post { onLogUpdated?.invoke() }
    }

    private fun appendLog(msg: String) {
        val ts = SimpleDateFormat("HH:mm:ss", Locale.getDefault()).format(Date())
        logs.add(0, "[$ts] $msg")
        while (logs.size > 40) {
            logs.removeAt(logs.size - 1)
        }
        mainHandler.post { onLogUpdated?.invoke() }
    }

    fun dispatchUpdate(context: Context, payload: Lf1Protocol.LiveFocusPayload, force: Boolean = false) {
        val now = SystemClock.elapsedRealtime()
        val uid = Lf1Protocol.keyToUid(payload.key)

        val state = sessions[payload.key]
        if (state != null && !force) {
            val sameText = state.lastTitle == payload.title &&
                state.lastContent == payload.content &&
                state.lastDesc == payload.desc
            val sameProgress = state.lastProgress == payload.progress
            if (sameText && sameProgress) {
                return
            }
            val elapsed = now - state.lastSentElapsedMs
            val progDelta = if (state.lastProgress != null && payload.progress != null) {
                kotlin.math.abs(payload.progress - state.lastProgress!!)
            } else {
                100
            }
            val isCompletion = payload.progress == 100 && state.lastProgress != 100
            if (sameText && !isCompletion && progDelta < 5 && elapsed < MIN_UPDATE_INTERVAL_MS) {
                return
            }
            state.seq += 1
            state.lastTitle = payload.title
            state.lastContent = payload.content
            state.lastDesc = payload.desc
            state.lastProgress = payload.progress
            state.lastSentElapsedMs = now
        } else {
            val nextSeq = (state?.seq ?: 0) + 1
            sessions[payload.key] = SessionState(
                uid = uid,
                srcPkg = payload.srcPkg,
                seq = nextSeq,
                lastTitle = payload.title,
                lastContent = payload.content,
                lastDesc = payload.desc,
                lastProgress = payload.progress,
                lastSentElapsedMs = now,
            )
        }

        val current = sessions[payload.key] ?: return
        val (header, body) = Lf1Protocol.encodeUpdate(payload, current.uid, current.seq)
        postTransientBridgeNotification(context, header, body)

        val progStr = payload.progress?.let { "$it%" } ?: "无进度"
        appendLog("↑ [${payload.sourceTag}] #${current.seq} ${payload.title} ($progStr)")
    }

    fun dispatchDismissByKey(context: Context, key: String) {
        val removed = sessions.remove(key) ?: return
        val (header, body) = Lf1Protocol.encodeDismiss(removed.uid, removed.srcPkg)
        postTransientBridgeNotification(context, header, body)
        appendLog("✕ 清除焦点 [${removed.srcPkg.substringAfterLast('.')}] uid=${removed.uid.toString(16)}")
    }

    fun dispatchExplicitDismiss(context: Context, key: String, srcPkg: String) {
        sessions.remove(key)
        val uid = Lf1Protocol.keyToUid(key)
        val (header, body) = Lf1Protocol.encodeDismiss(uid, srcPkg)
        postTransientBridgeNotification(context, header, body)
        appendLog("✕ 清除测试焦点 uid=${uid.toString(16)}")
    }

    private fun postTransientBridgeNotification(context: Context, header: String, body: String) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                appendLog("! 缺少通知发送权限，无法透传")
                return
            }
        }
        ensureChannel(context)
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        val notifId = notifIdSeq.incrementAndGet()
        val notif = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_bridge_notif)
            .setContentTitle(header)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setSilent(true)
            .setOngoing(false)
            .setAutoCancel(true)
            .build()

        nm.notify(notifId, notif)

        val cancelDelay = BridgePrefs.getAutoCancelMs(context)
        if (cancelDelay > 0L) {
            mainHandler.postDelayed({
                try {
                    nm.cancel(notifId)
                } catch (_: Throwable) {
                    // Ignore cancel failures.
                }
            }, cancelDelay)
        }
    }
}
