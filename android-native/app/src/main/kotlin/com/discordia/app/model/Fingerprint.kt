package com.discordia.app.model

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

@Immutable
data class Hsl(val hue: Int, val saturation: Int, val lightness: Int) {
    fun toColor(): Color = Color.hsl(hue.toFloat(), saturation / 100f, lightness / 100f)
}

/** The visual parts of a key, as `identity.rs` draws them; desktop and phone must agree. */
object Fingerprint {
    fun discriminator(pubkey: String): String = if (pubkey.length <= 4) pubkey else pubkey.takeLast(4)

    fun colorSignature(pubkey: String, n: Int): List<Hsl> {
        var h = 0u
        for (byte in pubkey.encodeToByteArray()) h = h * 31u + byte.toUByte().toUInt()
        return List(n) {
            h = h * 1_664_525u + 1_013_904_223u
            Hsl((h % 360u).toInt(), (62u + (h shr 9) % 24u).toInt(), (56u + (h shr 17) % 12u).toInt())
        }
    }

    fun signatureAccent(key: String): Color = colorSignature(key, 1).first().toColor()

    fun shortNpub(npub: String, head: Int, tail: Int): String =
        if (npub.length <= tail) npub else "${npub.take(head)}…${npub.takeLast(tail)}"

    /** `guilds.rs` `initials`: first letters of the first two words. */
    fun initials(name: String): String =
        name.split(' ', '\t', '\n').filter { it.isNotEmpty() }.take(2)
            .joinToString("") { it.substring(0, Character.charCount(it.codePointAt(0))) }
            .uppercase()
}
