package com.discordia.app.ui.agents

import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentLight
import com.discordia.app.model.AgentPlace
import com.discordia.app.model.AgentPreset
import com.discordia.app.model.PresetChoice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class AgentLogicTest {
    private val form = AgentForm(
        name = "Sage", prompt = "Helps.", preset = AgentPreset.Anthropic, model = "claude-opus-5-5",
        baseUrl = "https://api.anthropic.com", acpCommand = "", perMemberPerHour = 20, dailyTokens = 200_000,
        answerDms = true, dmAllow = "npub1a\nnpub1b", avatar = "media:" + "a".repeat(64) + ".png", banner = null, bio = "Hi",
    )

    @Test
    fun eachLightIsTheColourTheDotHas() {
        assertEquals(LightTone.Dim, lightTone(AgentLight.Off))
        assertEquals(LightTone.Warn, lightTone(AgentLight.Busy))
        assertEquals(LightTone.Success, lightTone(AgentLight.On))
        assertEquals(LightTone.Danger, lightTone(AgentLight.Failed))
        assertEquals(AgentLight.On, serverLight(online = true))
        assertEquals(AgentLight.Busy, serverLight(online = false))
    }

    @Test
    fun anotherProviderBringsItsAddressAndModel() {
        val ollama = PresetChoice(AgentPreset.Ollama, "Ollama (this computer)", false, true, "", "http://127.0.0.1:11434/v1")
        val moved = withPreset(form, ollama)
        assertEquals(AgentPreset.Ollama, moved.preset)
        assertEquals("http://127.0.0.1:11434/v1", moved.baseUrl)
        assertEquals("", moved.model)
        val same = PresetChoice(AgentPreset.Anthropic, "Anthropic", true, false, "claude-opus-5-5", "https://api.anthropic.com")
        assertSame("the same provider keeps the model as typed", form, withPreset(form, same))
    }

    @Test
    fun aNumberIsKeptOnlyWhenItParsesAndNeverUnderItsFloor() {
        assertEquals(1_000L, typedCount("5", 1_000))
        assertEquals(4_000L, typedCount(" 4000 ", 1_000))
        assertNull(typedCount("", 1))
        assertNull(typedCount("12a", 1))
    }

    @Test
    fun stopHereIsForServersNotDms() {
        assertFalse(stoppable(AgentPlace.Dms))
        assertTrue(stoppable(AgentPlace.SelfHost))
        assertTrue(stoppable(AgentPlace.Dial("quic://x", "x")))
    }

    @Test
    fun theFormSurvivesRecreationButAJustCroppedPictureDoesNot() {
        assertEquals(form, AgentFormCodec.decode(AgentFormCodec.encode(form)))
        val cropped = form.copy(banner = "data:image/jpeg;base64,AAAA")
        assertNull(AgentFormCodec.decode(AgentFormCodec.encode(cropped))?.banner)
        assertNull(AgentFormCodec.decode(listOf("too", "short")))
    }
}
