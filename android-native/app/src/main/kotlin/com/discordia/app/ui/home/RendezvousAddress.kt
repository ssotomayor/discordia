package com.discordia.app.ui.home

/** A rendezvous serves plain `ws://` on 7700 (it must see real peer addresses); `wss://` is the exception. */
const val RENDEZVOUS_PORT = 7700
const val RENDEZVOUS_TLS_PORT = 443

fun defaultRendezvousPort(secure: Boolean): Int = if (secure) RENDEZVOUS_TLS_PORT else RENDEZVOUS_PORT

/** What someone typed, split into the parts they gave; a null part was left out. */
data class RendezvousParts(val secure: Boolean?, val host: String, val port: Int?)

/** `u16::from_str`: digits with an optional `+`, nothing else, at most 65535. */
private fun parsePort(text: String): Int? {
    val digits = text.removePrefix("+")
    if (digits.isEmpty() || !digits.all { it in '0'..'9' }) return null
    return digits.toIntOrNull()?.takeIf { it <= 65535 }
}

// Rust's `to_ascii_lowercase`: a non-ASCII letter in a host is left as typed.
private fun String.asciiLowercase(): String = map { if (it in 'A'..'Z') it + 32 else it }.joinToString("")

fun splitRendezvous(raw: String): RendezvousParts? {
    val text = raw.trim()
    val schemeAt = text.indexOf("://")
    val secure: Boolean?
    val rest: String
    if (schemeAt >= 0) {
        secure = when (text.substring(0, schemeAt).asciiLowercase()) {
            "ws", "http" -> false
            "wss", "https" -> true
            else -> return null
        }
        rest = text.substring(schemeAt + 3)
    } else {
        secure = null
        rest = text
    }
    val authority = rest.split('/', '?', '#').first()
    val host: String
    val port: Int?
    if (authority.startsWith("[")) {
        val close = authority.indexOf(']')
        if (close < 0) return null
        val after = authority.substring(close + 1)
        port = when {
            after.startsWith(":") -> parsePort(after.substring(1)) ?: return null
            after.isEmpty() -> null
            else -> return null
        }
        host = "[" + authority.substring(1, close) + "]"
    } else {
        val colon = authority.lastIndexOf(':')
        if (colon < 0) {
            host = authority
            port = null
        } else if (!authority.substring(0, colon).contains(':')) {
            host = authority.substring(0, colon)
            port = parsePort(authority.substring(colon + 1)) ?: return null
        } else {
            host = "[$authority]"
            port = null
        }
    }
    val valid = host.isNotEmpty() && host.none { it.isWhitespace() } && port != 0
    return if (valid) RendezvousParts(secure, host, port) else null
}

/** The one spelling of a rendezvous, so the same one is never listed twice. */
fun rendezvousUrl(secure: Boolean, host: String, port: Int): String {
    val scheme = if (secure) "wss" else "ws"
    val lower = host.asciiLowercase()
    return if (secure && port == RENDEZVOUS_TLS_PORT) "$scheme://$lower" else "$scheme://$lower:$port"
}

fun normalizeRendezvous(text: String): String? {
    val parts = splitRendezvous(text) ?: return null
    val secure = parts.secure ?: false
    return rendezvousUrl(secure, parts.host, parts.port ?: defaultRendezvousPort(secure))
}

/** The host, and the port only when it is not the default, so two on one host still read differently. */
fun rendezvousLabel(url: String): String {
    val parts = splitRendezvous(url) ?: return url
    val port = parts.port
    return if (port != null && port != defaultRendezvousPort(parts.secure ?: false)) "${parts.host}:$port" else parts.host
}

/** `compose_rendezvous`: what the address box spells out beats the other fields. */
fun composeRendezvous(host: String, secure: Boolean, port: String): String? {
    val parts = splitRendezvous(host) ?: return null
    val tls = parts.secure ?: secure
    val chosen = parts.port ?: if (port.isBlank()) {
        defaultRendezvousPort(tls)
    } else {
        parsePort(port.trim())?.takeIf { it != 0 } ?: return null
    }
    return rendezvousUrl(tls, parts.host, chosen)
}
