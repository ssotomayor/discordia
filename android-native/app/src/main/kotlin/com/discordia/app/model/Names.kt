package com.discordia.app.model

/** `protocol::MAX_USERNAME_LEN`, counted in chars (code points). */
const val MAX_USERNAME_LEN = 32

/** `protocol::truncate_username`: filtered before the cap, so control runs cannot spend it. */
fun truncateUsername(raw: String): String {
    val out = StringBuilder()
    var kept = 0
    var i = 0
    while (i < raw.length && kept < MAX_USERNAME_LEN) {
        val cp = raw.codePointAt(i)
        i += Character.charCount(cp)
        if (!unsafeToDisplay(cp)) {
            out.appendCodePoint(cp)
            kept++
        }
    }
    return out.toString()
}

/** `protocol::unsafe_to_display`. */
fun unsafeToDisplay(cp: Int): Boolean =
    Character.getType(cp) == Character.CONTROL.toInt() ||
        cp == 0x2028 || cp == 0x2029 ||
        cp in 0x202A..0x202E || cp in 0x2066..0x2069
