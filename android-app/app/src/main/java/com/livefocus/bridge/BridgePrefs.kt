package com.livefocus.bridge

import android.content.Context

object BridgePrefs {
    private const val PREF_NAME = "livefocus_bridge_prefs"
    private const val KEY_ENABLED = "enabled"
    private const val KEY_PROGRESS_FALLBACK = "progress_fallback"
    private const val KEY_CLEAN_GENERAL_CARD = "clean_general_card"
    private const val KEY_AUTO_CANCEL_MS = "auto_cancel_ms"

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)

    fun isEnabled(context: Context): Boolean =
        prefs(context).getBoolean(KEY_ENABLED, true)

    fun setEnabled(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_ENABLED, enabled).apply()
    }

    /** Also bridge ongoing notifications with determinate progress bars (for apps not yet on API 36 ProgressStyle). */
    fun isProgressFallbackEnabled(context: Context): Boolean =
        prefs(context).getBoolean(KEY_PROGRESS_FALLBACK, true)

    fun setProgressFallbackEnabled(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_PROGRESS_FALLBACK, enabled).apply()
    }

    /**
     * Only attach Focus V1 progress bar (car/rider track) for ride/nav & delivery apps.
     * General apps keep the watchface top focus capsule while rendering a clean text-only Focus card.
     */
    fun isCleanGeneralCardEnabled(context: Context): Boolean =
        prefs(context).getBoolean(KEY_CLEAN_GENERAL_CARD, true)

    fun setCleanGeneralCardEnabled(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_CLEAN_GENERAL_CARD, enabled).apply()
    }

    /** Delay before auto-cancelling the transient phone-side bridge notification (0 = keep). */
    fun getAutoCancelMs(context: Context): Long =
        prefs(context).getLong(KEY_AUTO_CANCEL_MS, 2500L)

    fun setAutoCancelMs(context: Context, ms: Long) {
        prefs(context).edit().putLong(KEY_AUTO_CANCEL_MS, ms).apply()
    }
}
