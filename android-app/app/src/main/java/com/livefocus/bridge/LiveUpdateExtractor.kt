package com.livefocus.bridge

import android.app.Notification
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.service.notification.StatusBarNotification

/**
 * Detects and extracts live notification data from:
 * 1. Android 16 (API 36+) Native Live Updates (`Notification.ProgressStyle`,
 *    `hasPromotableCharacteristics()`, `FLAG_PROMOTED_ONGOING`, `android.requestPromotedOngoing`).
 * 2. ColorOS / Oplus Fluid Cloud (流体云) live notifications via known OEM extras.
 * 3. Optional fallback for ongoing determinate-progress notifications (navigation, delivery, ride-hailing).
 */
object LiveUpdateExtractor {

    private const val FLAG_PROMOTED_ONGOING_FALLBACK = 0x00020000

    private val IGNORED_PACKAGES = setOf(
        Lf1Protocol.BRIDGE_PACKAGE,
        "com.mi.health",
        "com.xiaomi.wearable",
        "com.xiaomi.hm.health",
        "android",
        "com.android.systemui",
    )

    private val RIDE_NAV_HINTS = listOf(
        "autonavi",
        "baidumap",
        "didi",
        "tencent.map",
        "t3go",
        "caocao",
        "shouqi",
        "uber",
        "maps",
        "amap",
        "gaode",
        "hellobike",
        "huaxiaozhu",
        "xiangdao",
        "ruqi",
        "lyft",
        "grab",
        "bolt",
        "waze",
    )

    private val DELIVERY_HINTS = listOf(
        "meituan",
        "sankuai",
        "waimai",
        "ele",
        "dianping",
        "jddj",
        "dada",
        "shansong",
        "sf.activity",
        "cainiao",
        "kfc",
        "mcdonalds",
        "starbucks",
        "luckin",
        "heytea",
        "chabaidao",
        "mixue",
        "dominos",
        "deliveroo",
        "ubereats",
        "doordash",
        "foodpanda",
        "grubhub",
    )

    private val BLUE_BAR_HINTS = listOf(
        "ele",
        "alipay",
        "autonavi",
        "baidumap",
        "didi",
        "12306",
        "MobileTicket",
        "sf.activity",
        "cainiao",
        "maps",
    )

    fun extract(
        context: Context,
        sbn: StatusBarNotification,
        allowProgressFallback: Boolean,
        cleanGeneralCard: Boolean = true,
    ): Lf1Protocol.LiveFocusPayload? {
        val pkg = sbn.packageName ?: return null
        if (pkg in IGNORED_PACKAGES) return null

        val notification = sbn.notification ?: return null
        // Skip summary group placeholders and media playback controls (band already has music control).
        if ((notification.flags and Notification.FLAG_GROUP_SUMMARY) != 0) return null
        val extras = notification.extras ?: Bundle.EMPTY
        val template = extras.getString(Notification.EXTRA_TEMPLATE) ?: ""
        if (template.contains("MediaStyle", ignoreCase = true)) return null

        val isProgressStyle = template.contains("ProgressStyle", ignoreCase = true)
        val isAndroid16Live = isAndroid16PromotedLive(notification, extras, isProgressStyle)
        val isColorOsFluid = isColorOsFluidCloud(extras)

        val progressPair = extractProgress(extras, isProgressStyle)
        val isOngoing = sbn.isOngoing || (notification.flags and Notification.FLAG_ONGOING_EVENT) != 0
        val isProgressFallback = allowProgressFallback && isOngoing && progressPair != null

        val sourceTag = when {
            isAndroid16Live -> "A16-Live"
            isColorOsFluid -> "ColorOS-Fluid"
            isProgressFallback -> "Progress"
            else -> return null
        }

        val appName = resolveAppName(context, pkg)
        val shortCritical = extractShortCriticalText(notification, extras)
        val notifTitle = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString()?.trim().orEmpty()
        val notifText = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()?.trim().orEmpty()
        val subText = extras.getCharSequence(Notification.EXTRA_SUB_TEXT)?.toString()?.trim().orEmpty()
        val bigText = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString()?.trim().orEmpty()

        // Watchface capsule displays `focusTitle` (Line 1), so prefer concise critical text.
        val focusTitle = when {
            shortCritical.isNotEmpty() -> shortCritical
            notifTitle.isNotEmpty() -> notifTitle
            subText.isNotEmpty() -> subText
            else -> appName
        }

        val focusContent = when {
            shortCritical.isNotEmpty() && notifTitle.isNotEmpty() && notifTitle != shortCritical -> notifTitle
            notifText.isNotEmpty() && notifText != focusTitle -> notifText
            bigText.isNotEmpty() && bigText != focusTitle -> bigText
            else -> appName
        }

        var focusDesc = when {
            shortCritical.isNotEmpty() && notifText.isNotEmpty() && notifText != focusContent -> notifText
            subText.isNotEmpty() && subText != focusTitle && subText != focusContent -> subText
            bigText.isNotEmpty() && bigText != focusTitle && bigText != focusContent -> bigText
            appName.isNotEmpty() && appName != focusTitle && appName != focusContent -> appName
            else -> ""
        }

        if (focusTitle.isBlank() && focusContent.isBlank()) return null

        val pkgLower = pkg.lowercase()
        val isRideOrNav = RIDE_NAV_HINTS.any { pkgLower.contains(it) }
        val isDelivery = DELIVERY_HINTS.any { pkgLower.contains(it) }
        val style = if (isRideOrNav) {
            Lf1Protocol.STYLE_RIDE_NAV
        } else {
            // Keep style=4 so watchface top focus capsule remains active on Band 10 Pro.
            Lf1Protocol.STYLE_DELIVERY_GENERAL
        }

        // Band Focus V1 progress bar always renders a 3D car (style=3) or delivery rider (style=4).
        // For general apps, omit progress (prog=-1 -> has_progress=0) to get a clean text-only
        // Focus card + watchface capsule without an unrelated rider/car icon.
        val bandProgress = if (cleanGeneralCard && !isRideOrNav && !isDelivery) {
            if (progressPair != null) {
                val pctToken = "$progressPair%"
                val alreadyShown = focusTitle.contains(pctToken) ||
                    focusContent.contains(pctToken) ||
                    focusDesc.contains(pctToken)
                if (!alreadyShown) {
                    focusDesc = if (focusDesc.isEmpty()) "进度 $pctToken" else "$focusDesc · $pctToken"
                }
            }
            null
        } else {
            progressPair
        }

        val colorRgb = if (style == Lf1Protocol.STYLE_RIDE_NAV || BLUE_BAR_HINTS.any { pkgLower.contains(it) }) {
            Lf1Protocol.COLOR_BLUE
        } else {
            Lf1Protocol.COLOR_DEFAULT_ORANGE
        }

        return Lf1Protocol.LiveFocusPayload(
            key = sbn.key,
            srcPkg = pkg,
            appName = appName,
            title = focusTitle,
            content = focusContent,
            desc = focusDesc,
            style = style,
            progress = bandProgress,
            colorRgb = colorRgb,
            sourceTag = sourceTag,
        )
    }

    private fun isAndroid16PromotedLive(
        notification: Notification,
        extras: Bundle,
        isProgressStyle: Boolean,
    ): Boolean {
        if (isProgressStyle) return true
        if ((notification.flags and FLAG_PROMOTED_ONGOING_FALLBACK) != 0) return true
        if (extras.getBoolean("android.requestPromotedOngoing", false)) return true
        if (Build.VERSION.SDK_INT >= 36) {
            try {
                if (notification.hasPromotableCharacteristics()) return true
            } catch (_: Throwable) {
                // Ignore OEM SDK discrepancies.
            }
        }
        return !extractShortCriticalText(notification, extras).isEmpty()
    }

    private fun isColorOsFluidCloud(extras: Bundle): Boolean {
        return try {
            for (k in extras.keySet()) {
                val kl = k.lowercase()
                if (kl.contains("seedling") ||
                    kl.contains("fluid") ||
                    kl.contains("capsule") ||
                    kl.contains("live_update") ||
                    kl.contains("oplus.notification.live") ||
                    kl.contains("miui.focus")
                ) {
                    return true
                }
            }
            false
        } catch (_: Throwable) {
            false
        }
    }

    private fun extractShortCriticalText(notification: Notification, extras: Bundle): String {
        if (Build.VERSION.SDK_INT >= 36) {
            try {
                val v = notification.shortCriticalText?.toString()?.trim()
                if (!v.isNullOrEmpty()) return v
            } catch (_: Throwable) {
                // Fall back to extras keys.
            }
        }
        val candidates = listOf(
            "android.shortCriticalText",
            "oplus.notification.seedling.capsule_text",
            "oplus.notification.capsule_title",
            "capsule_text",
            "capsuleTitle",
        )
        for (key in candidates) {
            val v = extras.getCharSequence(key)?.toString()?.trim()
            if (!v.isNullOrEmpty()) return v
        }
        return ""
    }

    /**
     * Computes 0..100 percentage from standard `EXTRA_PROGRESS`/`EXTRA_PROGRESS_MAX` or
     * Android 16 `Notification.ProgressStyle` segments. Returns `null` if indeterminate or absent.
     */
    private fun extractProgress(extras: Bundle, isProgressStyle: Boolean): Int? {
        val indeterminate = extras.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE, false)
        if (indeterminate) return null

        val max = extras.getInt(Notification.EXTRA_PROGRESS_MAX, 0)
        val prog = extras.getInt(Notification.EXTRA_PROGRESS, -1)
        if (max > 0 && prog >= 0) {
            return ((prog.toLong() * 100L) / max.toLong()).toInt().coerceIn(0, 100)
        }

        if (isProgressStyle) {
            // Android 16 ProgressStyle stores `android.progress` and `android.progressSegments` (Bundle list).
            val psProg = extras.getInt("android.progress", -1)
            val psMax = extras.getInt("android.progressMax", 0)
            if (psMax > 0 && psProg >= 0) {
                return ((psProg.toLong() * 100L) / psMax.toLong()).toInt().coerceIn(0, 100)
            }
            @Suppress("DEPRECATION")
            val segments = extras.getParcelableArrayList<Bundle>("android.progressSegments")
            if (!segments.isNullOrEmpty() && psProg >= 0) {
                var totalLen = 0
                for (seg in segments) {
                    totalLen += seg.getInt("length", 0)
                }
                if (totalLen > 0) {
                    return ((psProg.toLong() * 100L) / totalLen.toLong()).toInt().coerceIn(0, 100)
                }
            }
            if (psProg in 0..100) return psProg
        }
        return null
    }

    private fun resolveAppName(context: Context, pkg: String): String {
        return try {
            val pm = context.packageManager
            val info = pm.getApplicationInfo(pkg, PackageManager.ApplicationInfoFlags.of(0))
            pm.getApplicationLabel(info).toString()
        } catch (_: Throwable) {
            pkg.substringAfterLast('.')
        }
    }
}
