package com.discordia.app.i18n

enum class Language(val value: String) {
    English("en"),
    Spanish("es"),
    Portuguese("pt-BR"),
    ChineseSimplified("zh-CN"),
    Japanese("ja"),
    System("system");

    fun resolve(systemTag: String): Language = if (this == System) fromTag(systemTag) else this

    fun tag(systemTag: String): String = when (resolve(systemTag)) {
        Spanish -> "es"
        Portuguese -> "pt-BR"
        ChineseSimplified -> "zh-CN"
        Japanese -> "ja"
        else -> "en"
    }

    companion object {
        fun fromTag(tag: String): Language = when (asciiLowercase(tag.split('-', '_', '.', '@').first())) {
            "es" -> Spanish
            "pt" -> Portuguese
            "zh" -> ChineseSimplified
            "ja" -> Japanese
            else -> English
        }

        fun fromValue(value: String): Language = entries.firstOrNull { it.value == value } ?: System

        // Rust's to_ascii_lowercase: a locale-aware lowercase turns Turkish "İ" into two chars.
        private fun asciiLowercase(text: String): String =
            String(CharArray(text.length) { i -> text[i].let { if (it in 'A'..'Z') it + 32 else it } })
    }
}
