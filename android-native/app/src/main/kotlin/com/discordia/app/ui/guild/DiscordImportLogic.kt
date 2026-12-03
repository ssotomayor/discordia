package com.discordia.app.ui.guild

import java.util.Base64

/** The preview draws this many emojis, then "+N". */
const val SHOWN_EMOJIS = 24

/** A `data:` URL's bytes; only base64 ones come from the core, anything else is null. */
fun dataUrlBytes(url: String): ByteArray? {
    if (!url.startsWith("data:")) return null
    val comma = url.indexOf(',')
    if (comma < 0 || !url.substring(0, comma).endsWith(";base64")) return null
    return try {
        Base64.getDecoder().decode(url.substring(comma + 1))
    } catch (bad: IllegalArgumentException) {
        null
    }
}

/** How many emojis "+N" stands for. */
fun hiddenEmojis(count: Int): Int = (count - SHOWN_EMOJIS).coerceAtLeast(0)

/** A role's `#rrggbb` as ARGB; null keeps the theme's text colour, as Discord's default grey does. */
fun roleArgb(hex: String?): Long? {
    val digits = hex?.removePrefix("#")?.takeIf { it.length == 6 } ?: return null
    return digits.toLongOrNull(16)?.let { 0xFF000000L or it }
}
