package com.discordia.app.ui.guild

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class GuildAuditLogicTest {
    private val english: (String) -> String = { it }
    private val spanish: (String) -> String = { source ->
        mapOf(
            "kick" to "Expulsión",
            "ban" to "Expulsión permanente",
            "unban" to "Fin de expulsión permanente",
            "disconnect_voice" to "Desconexión de voz",
            "channel_access" to "Acceso al canal",
            "set_join_gate" to "Reglas de acceso",
            "set_panic_mode" to "Modo de bloqueo",
            "auto_panic" to "Bloqueo automático",
        )[source] ?: source
    }

    @Test
    fun everyActionTheServerRecordsHasASentence() {
        val recorded = listOf("kick", "ban", "unban", "disconnect_voice", "move_voice", "channel_access", "set_join_gate", "auto_panic")
        for (action in recorded) assertEquals(action, auditKind(action, "", english)?.action)
        assertEquals(AuditKind.Kick, auditKind("kick", "", english))
        assertEquals(AuditKind.MoveVoice, auditKind("move_voice", "a -> b", english))
        assertEquals(AuditKind.AutoLockdown, auditKind("auto_panic", "31 joins/min", english))
    }

    @Test
    fun lockdownReadsOnOrOffFromItsDetail() {
        assertEquals(AuditKind.LockdownOn, auditKind("set_panic_mode", "true", english))
        assertEquals(AuditKind.LockdownOff, auditKind("set_panic_mode", "false", english))
        assertNull(auditKind("set_panic_mode", "", english))
    }

    @Test
    fun anActionTheCoreAlreadyTranslatedIsStillRecognised() {
        assertEquals(AuditKind.Ban, auditKind("Expulsión permanente", "", spanish))
        assertEquals(AuditKind.Kick, auditKind("Expulsión", "", spanish))
        assertEquals(AuditKind.DisconnectVoice, auditKind("Desconexión de voz", "", spanish))
        assertEquals(AuditKind.LockdownOff, auditKind("Modo de bloqueo", "false", spanish))
        assertEquals(AuditKind.MoveVoice, auditKind("move_voice", "", spanish))
    }

    @Test
    fun anUnknownActionFallsBackToItsRawName() {
        assertNull(auditKind("purge_messages", "", english))
        assertNull(auditKind("", "", english))
        assertNull(auditKind("Algo nuevo", "", spanish))
    }

    @Test
    fun aSentenceIsCutAtItsPlaceholders() {
        assertEquals(
            listOf(SentencePart.Slot(0), SentencePart.Words(" disconnected "), SentencePart.Slot(1), SentencePart.Words(" from voice")),
            sentenceParts("{0} disconnected {1} from voice"),
        )
        assertEquals(
            listOf(SentencePart.Slot(1), SentencePart.Words(" は "), SentencePart.Slot(0), SentencePart.Words(" に")),
            sentenceParts("{1} は {0} に"),
        )
        assertEquals(listOf(SentencePart.Words("Lockdown turned itself on")), sentenceParts("Lockdown turned itself on"))
        assertEquals(listOf(SentencePart.Words("a {b} c { d")), sentenceParts("a {b} c { d"))
        assertEquals(emptyList<SentencePart>(), sentenceParts(""))
    }

    @Test
    fun everySentenceNamesWhoAndOnlyWhatItsTargetAllows() {
        for (kind in AuditKind.entries) {
            val slots = sentenceParts(kind.sentence.source).filterIsInstance<SentencePart.Slot>().map { it.index }.sorted()
            val expected = when {
                kind == AuditKind.AutoLockdown -> emptyList()
                kind.target == AuditTarget.None -> listOf(0)
                else -> listOf(0, 1)
            }
            assertEquals(kind.name, expected, slots)
        }
    }

    @Test
    fun aMoveNamesWhereItWentAndAccessItsCounts() {
        assertEquals("b2", moveDestination("a1 -> b2"))
        assertNull(moveDestination("a1"))
        assertNull(moveDestination(""))
        assertEquals(2 to 1, accessCounts("2 roles, 1 people"))
        assertNull(accessCounts(ACCESS_EVERYONE))
        assertNull(accessCounts("roles: Night owls"))
    }
}
