package com.discordia.app.ui.apps

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.AppConsent
import com.discordia.app.model.AppLookup
import com.discordia.app.model.Intent
import com.discordia.app.model.IntentGrant
import com.discordia.app.ui.workspace.pubkeyFromInput

/** What the install form shows under the key field for a lookup. */
sealed interface LookupView {
    data class Note(val text: StringKey, val argument: String? = null) : LookupView

    data class Consent(val consent: AppConsent) : LookupView
}

/** `InstallForm`'s `found`: nothing before a lookup, a note while the host and the relays answer. */
fun lookupView(lookup: AppLookup?): LookupView? = when (lookup) {
    null -> null
    is AppLookup.Looking -> LookupView.Note(StringKey("Looking…"))
    is AppLookup.NotOnHost -> LookupView.Note(StringKey("Looking on your relays… This host has never seen that app's manifest."))
    is AppLookup.Refused -> LookupView.Note(StringKey("That key's manifest was refused: {0}"), lookup.problem)
    is AppLookup.Found -> LookupView.Consent(lookup.consent)
}

/** One line of "It asks to"; a label is the client's English, translated as drawn. */
sealed interface ConsentLine {
    data class Grant(val label: String) : ConsentLine

    /** Highlighted when it reads what members write or who comes and goes. */
    data class Receive(val label: String, val privileged: Boolean) : ConsentLine

    data class Activity(val label: String) : ConsentLine

    data class Players(val count: Int) : ConsentLine

    data object Nothing : ConsentLine
}

/** `AppConsent`'s list, in its order: permissions, events, then the activity's. */
fun consentLines(consent: AppConsent): List<ConsentLine> = buildList {
    consent.permissions.forEach { add(ConsentLine.Grant(it.label)) }
    consent.intents.forEach { add(ConsentLine.Receive(it.label, it.privileged)) }
    consent.capabilities.forEach { add(ConsentLine.Activity(it.label)) }
    if (consent.maxPlayers > 1) add(ConsentLine.Players(consent.maxPlayers))
    if (consent.asksNothing) add(ConsentLine.Nothing)
}

/** What Install does next in `ManualInstall`. */
sealed interface ManualStep {
    data class Refuse(val message: String) : ManualStep

    /** A privileged intent is ticked: say what it reads before granting it. */
    data object Confirm : ManualStep

    data class Install(val key: String) : ManualStep
}

/** The key is checked first, then a privileged intent asks once; the core checks again. */
fun manualStep(input: String, chosen: List<Intent>, grants: List<IntentGrant>, confirming: Boolean): ManualStep {
    if (input.isBlank()) return ManualStep.Refuse("Enter the bot's public key.")
    val key = pubkeyFromInput(input).getOrElse { return ManualStep.Refuse(it.message.orEmpty()) }
    val privileged = grants.any { it.privileged && it.intent in chosen }
    return if (privileged && !confirming) ManualStep.Confirm else ManualStep.Install(key)
}

/** The confirmation's line for a privileged intent. */
fun readsLine(intent: Intent): StringKey? = when (intent) {
    Intent.MessageContent -> StringKey("• the text and images of every message in this guild")
    Intent.Members -> StringKey("• who joins and who leaves this guild")
    Intent.GuildMessages, Intent.Reactions -> null
}
