package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.ArgValue
import com.discordia.app.model.BotCommand
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.CommandArg
import com.discordia.app.model.CommandChoice
import com.discordia.app.model.CommandOption
import com.discordia.app.model.OptionKind
import com.discordia.app.model.Selection
import com.discordia.app.model.ShownWhen
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CommandLogicTest {
    private fun choice(id: String, label: String, vararg choices: Pair<String, String>) =
        CommandOption(id, label, "", required = true, kind = OptionKind.Choice(choices.map { CommandChoice(it.first, it.second) }))

    private fun integer(id: String, label: String, min: Long, max: Long, required: Boolean = true, shownWhen: ShownWhen? = null) =
        CommandOption(id, label, "", required, OptionKind.Integer(min, max), shownWhen)

    private fun members(id: String, label: String, min: Int, max: Int) = CommandOption(id, label, "", required = true, kind = OptionKind.Members(min, max))

    private fun key(c: Char) = c.toString().repeat(64)

    /** `bot_commands.rs` `cmd()`. */
    private val cmd = BotCommand("lechear", "Lechear", "", listOf(choice("game", "Juego", "smash" to "Smash"), integer("kills", "Kills", 0, 30, required = false)))

    /** `per_game()` in `bot_commands.rs`. */
    private val perGame = BotCommand(
        "lechear",
        "Lechear",
        "",
        listOf(
            choice("game", "Juego", "smash" to "Smash", "cod" to "CoD"),
            integer("players", "Jugadores", 1, 8, shownWhen = ShownWhen("game", listOf("smash"))),
            integer("kills", "Kills", 1, 30, required = false, shownWhen = ShownWhen("game", listOf("cod"))),
        ),
    )

    /** `lechear()` in `protocol`. */
    private val lechear = BotCommand(
        "lechear",
        "Lechear",
        "",
        listOf(choice("game", "Juego", "smash" to "Smash", "cod" to "CoD"), members("targets", "A quién", 1, 3), integer("kills", "Kills", 0, 30, required = false)),
    )

    @Test
    fun aFormBecomesTheArgsTheServerChecks() {
        val values = firstChoices(cmd) + ("kills" to " 12 ")
        val args = buildArgs(cmd, values, emptyMap()).getOrThrow()
        assertEquals(ArgValue.Choice("smash"), args[0].value)
        assertEquals(ArgValue.Integer(12), args[1].value)
    }

    @Test
    fun aBadNumberIsNamedBeforeItIsSent() {
        val values = firstChoices(cmd) + ("kills" to "doce")
        val error = buildArgs(cmd, values, emptyMap()).exceptionOrNull()?.message.orEmpty()
        assertTrue(error, "Kills" in error)
        assertTrue(buildArgs(cmd, firstChoices(cmd) + ("kills" to "99"), emptyMap()).isFailure)
    }

    @Test
    fun theFieldsFollowTheChoice() {
        val values = firstChoices(perGame)
        assertEquals(listOf("game", "players"), shownOptions(perGame, values).map { it.id })
        assertEquals(listOf("game", "kills"), shownOptions(perGame, values + ("game" to "cod")).map { it.id })
    }

    @Test
    fun aFieldFilledInAndThenHiddenIsNotSent() {
        val values = firstChoices(perGame) + ("players" to "4") + ("game" to "cod")
        assertEquals("only the game: players belongs to smash", 1, buildArgs(perGame, values, emptyMap()).getOrThrow().size)
    }

    @Test
    fun aPersonIsFoundByNameOrEitherSpellingOfTheirKey() {
        val p = Person("ab12".repeat(16), "Pepe Argento", "npub1xyz")
        for (needle in listOf("", "pepe", " ARGENTO ", "ab12ab", "npub1x")) assertTrue(needle, personMatches(p, needle))
        for (needle in listOf("moni", "12ab", "xyz")) assertFalse(needle, personMatches(p, needle))
    }

    @Test
    fun anEmptyOptionalFieldIsLeftOut() {
        assertEquals(1, buildArgs(cmd, firstChoices(cmd), emptyMap()).getOrThrow().size)
    }

    @Test
    fun argsComeBackInOptionOrderAndDeduplicated() {
        val args = listOf(CommandArg("targets", ArgValue.Members(listOf(key('a'), key('a'), key('b')))), CommandArg("game", ArgValue.Choice("cod")))
        val out = checkArgs(lechear, args).getOrThrow()
        assertEquals("game", out[0].id)
        assertEquals(ArgValue.Members(listOf(key('a'), key('b'))), out[1].value)
        assertEquals("an optional option left out stays out", 2, out.size)
    }

    @Test
    fun argsOutsideTheDeclarationAreRefused() {
        val game = CommandArg("game", ArgValue.Choice("smash"))
        val one = CommandArg("targets", ArgValue.Members(listOf(key('a'))))
        val refused = listOf(
            listOf(one),
            listOf(game, CommandArg("targets", ArgValue.Members(emptyList()))),
            listOf(CommandArg("game", ArgValue.Choice("r6")), one),
            listOf(game, one, CommandArg("kills", ArgValue.Integer(31))),
            listOf(game, one, CommandArg("kills", ArgValue.Text("3"))),
            listOf(game, one, CommandArg("extra", ArgValue.Integer(1))),
            listOf(game, CommandArg("targets", ArgValue.Members(listOf("nobody")))),
            listOf(game, game, one),
        )
        for (args in refused) assertTrue("accepted $args", checkArgs(lechear, args).isFailure)
    }

    @Test
    fun aDependentOptionIsRequiredOnlyWhileShown() {
        val smash = CommandArg("game", ArgValue.Choice("smash"))
        val cod = CommandArg("game", ArgValue.Choice("cod"))
        assertTrue("players is asked for smash", checkArgs(perGame, listOf(smash)).isFailure)
        assertEquals(2, checkArgs(perGame, listOf(smash, CommandArg("players", ArgValue.Integer(4)))).getOrThrow().size)
        assertEquals(1, checkArgs(perGame, listOf(cod)).getOrThrow().size)
        assertTrue("an answer to a hidden option is refused", checkArgs(perGame, listOf(cod, CommandArg("players", ArgValue.Integer(4)))).isFailure)
    }

    @Test
    fun textIsCleanedOfControlsAndCappedInCharacters() {
        assertEquals("ab", sanitizeLine(" a‮b\u0007 ", 10))
        assertEquals("éé", sanitizeLine("ééé", 2))
        val text = BotCommand("t", "T", "", listOf(CommandOption("note", "Note", "", required = false, kind = OptionKind.Text(3))))
        assertEquals(ArgValue.Text("abc"), checkArgs(text, listOf(CommandArg("note", ArgValue.Text("  abcdef")))).getOrThrow()[0].value)
        assertTrue("blank text is left out", checkArgs(text, listOf(CommandArg("note", ArgValue.Text("\u0007 ")))).getOrThrow().isEmpty())
    }

    @Test
    fun onePickReplacesAndSeveralAddUpToTheMost() {
        assertEquals(listOf("b"), pickMember(listOf("a"), "b", 1))
        assertEquals(listOf("a", "b"), pickMember(listOf("a"), "b", 3))
        assertEquals(listOf("a", "b"), pickMember(listOf("a", "b"), "c", 2))
        val people = List(60) { Person("k$it", "P$it", "npub$it") }
        assertEquals(PICKER_ROWS, pickerMatches(people, emptyList(), "").size)
        assertEquals(listOf("k1", "k10"), pickerMatches(people, listOf("k11"), "p1").take(2).map { it.pubkey })
    }

    @Test
    fun aCommandRunsInTheSelectedGuildsOpenTextChannel() {
        val channels = listOf(Channel("t", "g", "general", ChannelKind.Text, null, 0), Channel("v", "g", "Hangout", ChannelKind.Voice, null, 1))
        assertEquals("t", commandChannel(Selection(false, "g", "t"), channels)?.id)
        assertNull(commandChannel(Selection(false, "g", "v"), channels))
        assertNull(commandChannel(Selection(true, "g", "dm"), channels))
        assertEquals(StringKey("offline") to null, whereItRuns(online = false, channelName = "general"))
        assertEquals(StringKey("open a text channel to use them") to null, whereItRuns(online = true, channelName = null))
        assertEquals(StringKey("runs in #{0}") to "general", whereItRuns(online = true, channelName = "general"))
    }
}
