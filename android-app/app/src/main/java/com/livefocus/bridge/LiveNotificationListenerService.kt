package com.livefocus.bridge

import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification

class LiveNotificationListenerService : NotificationListenerService() {

    override fun onListenerConnected() {
        super.onListenerConnected()
        BridgeDispatcher.ensureChannel(this)
        if (!BridgePrefs.isEnabled(this)) return
        // Sync any already-active live updates when listener attaches.
        val allowFallback = BridgePrefs.isProgressFallbackEnabled(this)
        val cleanGeneralCard = BridgePrefs.isCleanGeneralCardEnabled(this)
        try {
            activeNotifications?.forEach { sbn ->
                val payload = LiveUpdateExtractor.extract(this, sbn, allowFallback, cleanGeneralCard)
                if (payload != null) {
                    BridgeDispatcher.dispatchUpdate(this, payload)
                }
            }
        } catch (_: Throwable) {
            // Active notifications may be unavailable during rapid reconnects.
        }
    }

    override fun onNotificationPosted(sbn: StatusBarNotification?) {
        if (sbn == null) return
        if (!BridgePrefs.isEnabled(this)) return
        val allowFallback = BridgePrefs.isProgressFallbackEnabled(this)
        val cleanGeneralCard = BridgePrefs.isCleanGeneralCardEnabled(this)
        val payload = LiveUpdateExtractor.extract(this, sbn, allowFallback, cleanGeneralCard) ?: return
        BridgeDispatcher.dispatchUpdate(this, payload)
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification?) {
        if (sbn == null) return
        if (!BridgePrefs.isEnabled(this)) return
        BridgeDispatcher.dispatchDismissByKey(this, sbn.key)
    }
}
