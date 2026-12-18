package com.gromi.app.i18n

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// Ported from the tests in client/src/i18n.rs, against the same messages.json.
class I18nTest {
    private val catalog: Catalog by lazy {
        val stream = checkNotNull(javaClass.getResourceAsStream("/messages.json")) { "messages.json is not on the test classpath" }
        stream.bufferedReader().use { Catalog.parse(it.readText()) }
    }

    private fun i18n(language: Language) = I18n(catalog, language)

    @Test
    fun androidCallErrorsAndCountsInSpanish() {
        val es = i18n(Language.Spanish)
        assertEquals("1 conectado", es.t("1 online"))
        assertEquals("Lobby · 1 conectado", es.t("{0} · 1 connected", "Lobby"))
        assertEquals("1 día", es.label("1 day"))
        assertEquals("Se rechazó compartir pantalla.", es.message("Couldn't share your screen: Screen sharing was refused."))
        assertEquals("Abre la app y toca el canal de voz para reconectarte.",
            es.message("all voice endpoints failed — local: Android could not keep this call active in the background."))
    }

    @Test
    fun regionalLanguagesAndUnsupportedLanguages() {
        for (tag in listOf("es-AR", "es_ES.UTF-8", "ES-mx")) assertEquals(tag, Language.Spanish, Language.fromTag(tag))
        for (tag in listOf("pt-BR", "pt_PT.UTF-8")) assertEquals(tag, Language.Portuguese, Language.fromTag(tag))
        for (tag in listOf("zh", "zh-CN", "zh-Hans", "zh_Hans_CN.UTF-8", "zh-SG")) {
            assertEquals(tag, Language.ChineseSimplified, Language.fromTag(tag))
        }
        for (tag in listOf("ja", "ja-JP", "ja_JP.UTF-8")) assertEquals(tag, Language.Japanese, Language.fromTag(tag))
        for (tag in listOf("en-US", "de-DE", "C", "")) assertEquals(tag, Language.English, Language.fromTag(tag))
    }

    @Test
    fun systemResolvesFromTheDeviceTagAndAnExplicitChoiceDoesNot() {
        assertEquals(Language.Spanish, Language.System.resolve("es-419"))
        assertEquals(Language.English, Language.System.resolve("tr-TR"))
        assertEquals(Language.Japanese, Language.Japanese.resolve("es-ES"))
        assertEquals("pt-BR", Language.System.tag("pt-PT"))
        assertEquals("en", Language.System.tag("de-DE"))
    }

    @Test
    fun settingValuesRoundTripAndUnknownOnesMeanSystem() {
        for (language in Language.entries) assertEquals(language, Language.fromValue(language.value))
        assertEquals(Language.System, Language.fromValue("future-language"))
    }

    @Test
    fun interpolationKeepsUserContentLiteral() {
        assertEquals("Hola: Ana {1} / Ana {1}", interpolate("{1}: {0} / {0}", listOf("Ana {1}", "Hola")))
        assertEquals("Unknown value", i18n(Language.Spanish).t("Unknown {0}", "value"))
        assertEquals("{x} {9} {", interpolate("{x} {9} {", listOf("a")))
    }

    @Test
    fun missingKeysAndEnglishFallBackToTheSource() {
        assertEquals("Not a key in the catalog", i18n(Language.Japanese).t("Not a key in the catalog"))
        assertEquals("Settings", i18n(Language.English).t("Settings"))
        assertEquals("Settings", I18n.English.t("Settings"))
    }

    @Test
    fun legacyErrorsPreserveDetailsAndRequireACompleteMatch() {
        assertEquals(
            "No se pudo iniciar tu cámara: device {0}",
            i18n(Language.Spanish).message("Couldn't start your camera: device {0}"),
        )
        assertEquals(
            "Não foi possível iniciar sua câmera: device",
            i18n(Language.Portuguese).message("Couldn't start your camera: device"),
        )
        assertEquals("Unknown error from a new server", i18n(Language.Spanish).message("Unknown error from a new server"))
        assertNull(capture("Hello {0} / {0}", "Hello Ana / Bob"))
        assertEquals(
            "Não foi possível liberar a prévia da câmera",
            i18n(Language.Portuguese).message("Could not release the camera preview"),
        )
    }

    @Test
    fun diagnosticArgumentsAndPermissionPluralsTranslateInEachLanguage() {
        for ((language, expected, permission) in listOf(
            Triple(Language.English, "sent / {0} packets received / 2 lost", "2 permissions"),
            Triple(Language.Spanish, "sent / {0} paquetes recibidos / 2 perdidos", "2 permisos"),
            Triple(Language.Portuguese, "sent / {0} pacotes recebidos / 2 perdidos", "2 permissões"),
        )) {
            assertEquals(expected, i18n(language).t("{0} packets received / {1} lost", "sent / {0}", "2"))
            assertEquals(permission, i18n(language).t("{0} permissions", "2"))
        }
    }

    @Test
    fun cameraErrorsAndNameAvailabilityFollowTheSelectedLanguage() {
        val camera = "Camera permission is required. Enable it in Android app settings."
        for ((language, translated, availability, error) in listOf(
            Row(Language.English, camera, "free in 3h", "Error"),
            Row(Language.Spanish, "Se necesita permiso para usar la cámara. Habilitalo en los ajustes de Android.", "libre en 3 h", "Error"),
            Row(Language.Portuguese, "É necessária permissão para usar a câmera. Ative-a nas configurações do Android.", "livre em 3 h", "Erro"),
            Row(Language.ChineseSimplified, "需要摄像头权限。请在 Android 应用设置中启用。", "3 小时后可用", "错误"),
            Row(Language.Japanese, "カメラの権限が必要です。Android のアプリ設定で許可してください。", "3 時間後に使用可能", "エラー"),
        )) {
            val strings = i18n(language)
            assertEquals(translated, strings.message(camera))
            assertEquals(availability, strings.t("free in {0}h", "3"))
            assertEquals(error, strings.t("Error"))
            assertEquals(
                "unknown external detail: Ana {0} https://example.test",
                strings.message("unknown external detail: Ana {0} https://example.test"),
            )
        }
    }

    @Test
    fun pluralsPickTheFormByCount() {
        for ((language, expected) in listOf(
            Language.Spanish to "Ajustes / 1 clave",
            Language.Portuguese to "Configurações / 1 chave",
            Language.ChineseSimplified to "设置 / 1 个密钥",
            Language.Japanese to "設定 / 1 個の鍵",
            Language.English to "Settings / 1 key",
        )) {
            val strings = i18n(language)
            assertEquals(expected, strings.t("Settings") + " / " + strings.plural("{0} key", "{0} keys", 1))
        }
        assertEquals("2 keys", i18n(Language.English).plural("{0} key", "{0} keys", 2))
    }

    @Test
    fun catalogIsValidAndPreservesArguments() {
        val text = checkNotNull(javaClass.getResourceAsStream("/messages.json")).bufferedReader().use { it.readText() }
        val parsed = kotlinx.serialization.json.Json.parseToJsonElement(text) as kotlinx.serialization.json.JsonObject
        assertFalse(parsed.isEmpty())
        for ((source, value) in parsed) {
            val translations = (value as kotlinx.serialization.json.JsonArray).map {
                (it as kotlinx.serialization.json.JsonPrimitive).content
            }
            assertEquals(source, 4, translations.size)
            for (translation in translations) {
                assertTrue(source, translation.isNotBlank())
                for (index in 0 until 20) {
                    val marker = "{$index}"
                    assertEquals("$source: $translation", source.split(marker).size, translation.split(marker).size)
                }
            }
        }
    }

    private data class Row(val language: Language, val camera: String, val availability: String, val error: String)
}
