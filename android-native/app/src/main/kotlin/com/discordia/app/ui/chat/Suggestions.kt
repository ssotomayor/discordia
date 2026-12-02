package com.discordia.app.ui.chat

import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.UnicodeEmoji
import java.util.Locale

/** `MAX_SUGGESTIONS`. */
const val MAX_SUGGESTIONS = 8

/** `ComposerPick`, with the name the list shows. */
sealed interface Suggestion {
    val name: String

    data class Mention(val pubkey: String, val username: String, override val name: String, val avatar: String? = null) : Suggestion
    data class Unicode(val glyph: String, override val name: String) : Suggestion
    data class Custom(val code: String, val media: String) : Suggestion {
        override val name: String get() = code
    }
}

/**
 * `chat_mentions::active_token`: `@` opens at once, after nothing or whitespace, and name
 * characters only follow it, so an address or `@@` never opens the list.
 */
fun mentionToken(before: String): String? {
    val at = before.lastIndexOf('@')
    if (at < 0) return null
    val query = before.substring(at + 1)
    if (!query.all { it.isLetterOrDigit() || it == '_' || it == '.' || it == '-' }) return null
    if (at > 0 && !before[at - 1].isWhitespace()) return null
    return "@" + query.lowercase(Locale.ROOT)
}

/** `active_token`: two or more name characters after a colon that starts a word, so a URL or a time never opens it. */
fun emojiToken(before: String): String? {
    val colon = before.lastIndexOf(':')
    if (colon < 0) return null
    val token = before.substring(colon + 1)
    if (token.length < 2 || !token.all { (it.code < 128 && it.isLetterOrDigit()) || it == '_' }) return null
    if (colon > 0 && !before[colon - 1].isWhitespace()) return null
    return token.lowercase(Locale.ROOT)
}

/** `completion_token`: a mention before an emoji. */
fun completionToken(before: String): String? = mentionToken(before) ?: emojiToken(before)

/** `chat_mentions::suggestions`: deduplicated by key, prefix matches first, then by name and key. */
fun rankMentions(candidates: List<MentionCandidate>, query: String): List<Suggestion.Mention> {
    val seen = HashSet<String>()
    return candidates
        .filter { seen.add(it.pubkey) }
        .mapNotNull { candidate ->
            val display = candidate.displayName.lowercase(Locale.ROOT)
            val canonical = candidate.username.lowercase(Locale.ROOT)
            if (query !in display && query !in canonical) return@mapNotNull null
            val prefix = display.startsWith(query) || canonical.startsWith(query)
            Triple(!prefix, display, candidate)
        }
        .sortedWith(compareBy<Triple<Boolean, String, MentionCandidate>> { it.first }.thenBy { it.second }.thenBy { it.third.pubkey })
        .take(MAX_SUGGESTIONS)
        .map { (_, _, c) -> Suggestion.Mention(c.pubkey, c.username, c.displayName, c.avatar) }
}

/**
 * `emoji_suggestions`: prefix matches before substring ones, this conversation's emoji before
 * the built-in set within each, and the built-in set shortest name first, then alphabetical.
 */
fun rankEmoji(token: String, custom: List<CustomEmoji>, unicode: List<UnicodeEmoji>): List<Suggestion> {
    val out = mutableListOf<Suggestion>()
    for (prefix in listOf(true, false)) {
        fun hit(name: String) = if (prefix) name.startsWith(token) else !name.startsWith(token) && token in name
        custom.filter { hit(it.shortcode) }.mapTo(out) { Suggestion.Custom(it.shortcode, it.media) }
        unicode.filter { hit(it.name) }
            .sortedWith(compareBy<UnicodeEmoji> { it.name.length }.thenBy { it.name })
            .mapTo(out) { Suggestion.Unicode(it.glyph, it.name) }
        if (out.size >= MAX_SUGGESTIONS) break
    }
    return out.take(MAX_SUGGESTIONS)
}

/** `suggestions_now`. */
fun suggestionsFor(
    token: String,
    mentions: () -> List<MentionCandidate>,
    custom: List<CustomEmoji>,
    unicode: () -> List<UnicodeEmoji>,
): List<Suggestion> =
    if (token.startsWith("@")) rankMentions(mentions(), token.substring(1)) else rankEmoji(token, custom, unicode())

/** `pick_emoji`: what a pick puts in the recent list, the glyph or `:code:`. */
fun recentKey(pick: Suggestion): String? = when (pick) {
    is Suggestion.Unicode -> pick.glyph
    is Suggestion.Custom -> ":${pick.code}:"
    is Suggestion.Mention -> null
}
