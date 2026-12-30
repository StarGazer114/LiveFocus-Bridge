package com.livefocus.bridge

/**
 * Shared LF1 wire protocol encoder matching `livefocus_bridge/src/protocol.rs` and `PROTOCOL.md`.
 */
object Lf1Protocol {
    const val BRIDGE_PACKAGE = "com.livefocus.bridge"

    const val STYLE_RIDE_NAV = 3
    const val STYLE_DELIVERY_GENERAL = 4

    const val COLOR_DEFAULT_ORANGE = 0
    const val COLOR_BLUE = 0x1677FF

    data class LiveFocusPayload(
        val key: String,
        val srcPkg: String,
        val appName: String,
        val title: String,
        val content: String,
        val desc: String,
        val style: Int,
        val progress: Int?, // null = hide progress bar, 0..100 = show bar
        val colorRgb: Int,  // 0 = default orange, 0x1677FF = blue
        val sourceTag: String,
    )

    /** Deterministic non-zero 32-bit FNV-1a hash used as Focus notification UID on the band. */
    fun keyToUid(key: String): Long {
        var h = 0x811C9DC5L
        for (b in key.toByteArray(Charsets.UTF_8)) {
            h = h xor (b.toLong() and 0xFFL)
            h = (h * 0x01000193L) and 0xFFFFFFFFL
        }
        return if (h == 0L) 1L else h
    }

    private fun sanitizeLine(raw: String, maxChars: Int): String {
        val cleaned = raw
            .replace('\r', ' ')
            .replace('\n', ' ')
            .replace('\u0000', ' ')
            .trim()
        return if (cleaned.length > maxChars) cleaned.substring(0, maxChars) else cleaned
    }

    private fun sanitizePkg(pkg: String): String {
        val trimmed = pkg.trim()
        if (trimmed.isEmpty() || trimmed.length > 60) return BRIDGE_PACKAGE
        val ok = trimmed.all { it.isLetterOrDigit() || it == '.' || it == '_' || it == '-' }
        return if (ok) trimmed else BRIDGE_PACKAGE
    }

    fun encodeUpdate(payload: LiveFocusPayload, uid: Long, seq: Int): Pair<String, String> {
        val uidHex = uid.toString(16)
        val style = if (payload.style == STYLE_RIDE_NAV) STYLE_RIDE_NAV else STYLE_DELIVERY_GENERAL
        val prog = payload.progress?.coerceIn(0, 100)?.toString() ?: "-1"
        val colorHex = if (payload.colorRgb == 0) "0" else String.format("%06x", payload.colorRgb and 0xFFFFFF)
        val pkg = sanitizePkg(payload.srcPkg)

        val header = "LF1|U|$uidHex|$seq|$style|$prog|$colorHex|$pkg"

        val line1 = sanitizeLine(payload.title, 30).ifEmpty { sanitizeLine(payload.appName, 20).ifEmpty { "实况通知" } }
        val line2 = sanitizeLine(payload.content, 56).ifEmpty { line1 }
        val line3 = sanitizeLine(payload.desc, 48)

        val body = buildString {
            append(line1)
            append('\n')
            append(line2)
            if (line3.isNotEmpty()) {
                append('\n')
                append(line3)
            }
        }
        return header to body
    }

    fun encodeDismiss(uid: Long, srcPkg: String): Pair<String, String> {
        val uidHex = uid.toString(16)
        val pkg = sanitizePkg(srcPkg)
        return "LF1|D|$uidHex|$pkg" to "dismiss"
    }
}
