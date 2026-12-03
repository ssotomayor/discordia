package com.discordia.app.ui.agents

import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentLight
import com.discordia.app.model.AgentPlace
import com.discordia.app.model.AgentPreset
import com.discordia.app.model.PresetChoice

/** `dot`: which of the theme's colours a status light is. */
enum class LightTone { Dim, Warn, Success, Danger }

fun lightTone(light: AgentLight): LightTone = when (light) {
    AgentLight.Off -> LightTone.Dim
    AgentLight.Busy -> LightTone.Warn
    AgentLight.On -> LightTone.Success
    AgentLight.Failed -> LightTone.Danger
}

/** A server agent has no runs, only whether the server says it is online. */
fun serverLight(online: Boolean): AgentLight = if (online) AgentLight.On else AgentLight.Busy

/** Which agent the panel shows; a null key is a new one. */
sealed interface AgentPick {
    data class Mine(val pubkey: String?) : AgentPick

    data class OnServer(val pubkey: String?) : AgentPick
}

/** The provider select's `onchange`: a different preset brings its own address and model. */
fun withPreset(form: AgentForm, choice: PresetChoice): AgentForm =
    if (form.preset == choice.preset) form else form.copy(preset = choice.preset, baseUrl = choice.baseUrl, model = choice.defaultModel)

/** A number field as typed: kept only when it parses, and never under [min]. */
fun typedCount(text: String, min: Long): Long? = text.trim().toLongOrNull()?.coerceAtLeast(min)

/** Stop here is offered for a server, not for the DMs it answers. */
fun stoppable(place: AgentPlace): Boolean = place !is AgentPlace.Dms

/**
 * [AgentForm] as saved state holds it. A picture just cropped is a `data:` URL of up to 2 MiB,
 * past what a Bundle may carry, so a recreated editor shows it unpicked rather than crash.
 */
object AgentFormCodec {
    private const val FIELDS = 13

    fun encode(form: AgentForm): ArrayList<String> = arrayListOf(
        form.name, form.prompt, form.preset.name, form.model, form.baseUrl, form.acpCommand,
        form.perMemberPerHour.toString(), form.dailyTokens.toString(), form.answerDms.toString(), form.dmAllow,
        keptPicture(form.avatar), keptPicture(form.banner), form.bio,
    )

    fun decode(parts: List<String>): AgentForm? {
        if (parts.size != FIELDS) return null
        val preset = AgentPreset.entries.firstOrNull { it.name == parts[2] } ?: return null
        return AgentForm(
            name = parts[0],
            prompt = parts[1],
            preset = preset,
            model = parts[3],
            baseUrl = parts[4],
            acpCommand = parts[5],
            perMemberPerHour = parts[6].toIntOrNull() ?: return null,
            dailyTokens = parts[7].toLongOrNull() ?: return null,
            answerDms = parts[8].toBoolean(),
            dmAllow = parts[9],
            avatar = parts[10].ifEmpty { null },
            banner = parts[11].ifEmpty { null },
            bio = parts[12],
        )
    }

    private fun keptPicture(value: String?): String = value?.takeUnless { it.startsWith("data:") }.orEmpty()
}
