package com.gromi.app.i18n

import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/** An English source string, for keys held in data rather than passed to [I18n.t] at the call site. */
@JvmInline
value class StringKey(val source: String)

/** `client/locales/messages.json`: each English source maps to `[es, pt-BR, zh-CN, ja]`. */
class Catalog(private val entries: Map<String, List<String>>) {

    // Rust walks a BTreeMap, so the first matching template is the least in code point order.
    internal val templates: List<String> by lazy {
        entries.keys.filter { "{0}" in it }.sortedWith { a, b -> compareCodePoints(a, b) }
    }

    operator fun contains(source: String): Boolean = source in entries

    fun lookup(language: Language, source: String): String {
        val column = when (language) {
            Language.Spanish -> 0
            Language.Portuguese -> 1
            Language.ChineseSimplified -> 2
            Language.Japanese -> 3
            else -> return source
        }
        val translated = entries[source]?.getOrNull(column)
        return if (translated.isNullOrEmpty()) source else translated
    }

    companion object {
        val Empty = Catalog(emptyMap())

        private val serializer = MapSerializer(String.serializer(), ListSerializer(String.serializer()))

        fun parse(json: String): Catalog = Catalog(Json.decodeFromString(serializer, json))
    }
}

/** What `i18n.rs` does, for one resolved language. */
class I18n(private val catalog: Catalog, val language: Language) {

    fun t(source: String, vararg arguments: String): String =
        interpolate(catalog.lookup(language, source), arguments.asList())

    fun t(key: StringKey, vararg arguments: String): String =
        interpolate(catalog.lookup(language, key.source), arguments.asList())

    fun label(source: String): String = catalog.lookup(language, source)

    fun plural(one: String, other: String, count: Int): String =
        t(if (count == 1) one else other, count.toString())

    /**
     * An English error from the core. Unlike `i18n::message`, a "you need the … permission"
     * error is not rewritten: that needs the permission labels, which the core will supply.
     */
    fun message(source: String): String {
        if (source == "Couldn't share your screen: Screen sharing was refused.") return t("Screen sharing was refused.")
        if (source.startsWith("all voice endpoints failed") && source.contains("Android could not keep this call active")) {
            return t("Open the app and tap the voice channel to reconnect.")
        }
        if (source.startsWith("all voice endpoints failed") && source.contains("the voice server is not answering")) {
            return t("The voice server is not answering. Try again.")
        }
        if (language == Language.English || source in catalog) return t(source)
        for (template in catalog.templates) {
            val prefix = template.substringBefore('{')
            if (prefix.encodeToByteArray().size < 8 || !source.startsWith(prefix)) continue
            val arguments = capture(template, source) ?: continue
            return interpolate(catalog.lookup(language, template), arguments)
        }
        return source
    }

    companion object {
        val English = I18n(Catalog.Empty, Language.English)
    }
}

internal fun interpolate(template: String, arguments: List<String>): String {
    val output = StringBuilder(template.length)
    var rest = 0
    while (true) {
        val start = template.indexOf('{', rest)
        if (start < 0) break
        output.append(template, rest, start)
        val end = template.indexOf('}', start)
        val value = if (end < 0) null else template.substring(start + 1, end).toIntOrNull()?.let(arguments::getOrNull)
        if (value != null) {
            output.append(value)
            rest = end + 1
        } else {
            output.append('{')
            rest = start + 1
        }
    }
    output.append(template, rest, template.length)
    return output.toString()
}

internal fun capture(template: String, source: String): List<String>? {
    var rest = source
    var pattern = template
    val arguments = mutableListOf<String>()
    while (true) {
        val start = pattern.indexOf('{')
        if (start < 0) break
        val literal = pattern.substring(0, start)
        if (!rest.startsWith(literal)) return null
        rest = rest.substring(literal.length)
        val end = pattern.indexOf('}', start)
        if (end < 0) return null
        val index = pattern.substring(start + 1, end).toIntOrNull()?.takeIf { it >= 0 } ?: return null
        pattern = pattern.substring(end + 1)
        val next = pattern.substringBefore('{')
        val size = if (next.isEmpty()) rest.length else rest.indexOf(next).takeIf { it >= 0 } ?: return null
        val value = rest.substring(0, size)
        when {
            index < arguments.size -> if (arguments[index] != value) return null
            index == arguments.size -> arguments.add(value)
            else -> return null
        }
        rest = rest.substring(size)
    }
    return if (rest == pattern) arguments else null
}

private fun compareCodePoints(a: String, b: String): Int {
    var i = 0
    var j = 0
    while (i < a.length && j < b.length) {
        val x = a.codePointAt(i)
        val y = b.codePointAt(j)
        if (x != y) return x.compareTo(y)
        i += Character.charCount(x)
        j += Character.charCount(y)
    }
    return (a.length - i).compareTo(b.length - j)
}
