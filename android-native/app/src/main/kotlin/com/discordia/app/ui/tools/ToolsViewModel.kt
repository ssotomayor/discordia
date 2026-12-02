package com.discordia.app.ui.tools

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.BotCommand
import com.discordia.app.model.CroppedImage
import com.discordia.app.model.MessageRow
import com.discordia.app.ui.chat.STORED_IMAGE_EXTENSIONS
import java.io.File
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Which pane the events dialog shows; [Edit] names its event. */
sealed interface EventPane {
    data object Listing : EventPane
    data object New : EventPane
    data class Edit(val eventId: String) : EventPane
}

/** `CommandForm`: a command whose fields are being filled in. */
data class CommandForm(val botPubkey: String, val command: String)

/**
 * The chat header's tools panel and the dialogs they and the composer open, which mount at the
 * root over everything (trap 22). Targets and typed fields survive process death; results do not.
 */
class ToolsViewModel(
    val core: Core,
    private val platform: Platform,
    private val saved: SavedStateHandle,
) : ViewModel() {

    var panel by mutableStateOf(saved.get<String>(PANEL)?.let { name -> ToolPanel.entries.firstOrNull { it.name == name } })
        private set

    /** The channel [panel] belongs to: `ChatTools` is keyed by it, so another channel starts closed and empty. */
    var panelChannel by mutableStateOf(saved.get<String>(PANEL_CHANNEL))
        private set

    var search by mutableStateOf(restoreSearch())
        private set
    var results by mutableStateOf<List<MessageRow>?>(null)
        private set
    var offset by mutableIntStateOf(0)
        private set
    var searching by mutableStateOf(false)
        private set
    var toolError by mutableStateOf<String?>(null)
        private set
    private var searchJob: Job? = null

    var pollChannel by mutableStateOf(saved.get<String>(POLL))
        private set
    var eventsGuild by mutableStateOf(saved.get<String>(EVENTS))
        private set
    var eventPane by mutableStateOf(restorePane())
        private set
    var bookmarksOpen by mutableStateOf(saved.get<Boolean>(BOOKMARKS) == true)
        private set

    var commandForm by mutableStateOf(restoreForm())
        private set
    var commandValues by mutableStateOf(restoreValues())
        private set
    var commandPicked by mutableStateOf(restorePicked())
        private set
    var commandError by mutableStateOf<String?>(null)
        private set

    // The header's tools.

    /** `toggle`: the same button closes it; Pinned asks for the pins as it opens. */
    fun toggle(channelId: String, next: ToolPanel) {
        if (panelChannel != channelId) resetPanel(channelId)
        val opening = panel != next
        storePanel(if (opening) next else null)
        toolError = null
        if (opening && next == ToolPanel.Pins) runSearch(channelId, 0, onlyPins = true)
        if (opening && next == ToolPanel.Files) core.refreshStickers()
    }

    fun closePanel() = storePanel(null)

    fun editSearch(next: SearchForm) {
        search = next
        saved[SEARCH] = arrayListOf(
            next.text,
            next.author.orEmpty(),
            next.after?.toEpochDay()?.toString().orEmpty(),
            next.before?.toEpochDay()?.toString().orEmpty(),
            next.files.toString(),
            next.pins.toString(),
        )
    }

    /** `search(page, only_pins)`: the last request's results go at once, as a new request id hides them. */
    fun runSearch(channelId: String, page: Int, onlyPins: Boolean) {
        val query = searchQuery(search, onlyPins).getOrElse {
            toolError = it.message
            return
        }
        searchJob?.cancel()
        offset = page
        toolError = null
        results = null
        searching = true
        searchJob = viewModelScope.launch {
            core.searchMessages(channelId, query, page)
                .onSuccess { results = it }
                .onFailure { toolError = it.message ?: it.toString() }
            searching = false
        }
    }

    /** A result's time: the conversation jumps to it, and the panel closes. */
    fun jumpTo(row: MessageRow) {
        core.jumpTo(row.channelId, row.id, row.createdAtMillis)
        storePanel(null)
    }

    private fun resetPanel(channelId: String) {
        searchJob?.cancel()
        storePanel(null)
        panelChannel = channelId
        saved[PANEL_CHANNEL] = channelId
        editSearch(SearchForm())
        results = null
        searching = false
        offset = 0
        toolError = null
    }

    private fun storePanel(next: ToolPanel?) {
        panel = next
        saved[PANEL] = next?.name
    }

    private fun restoreSearch(): SearchForm {
        val f = saved.get<ArrayList<String>>(SEARCH)?.takeIf { it.size == 6 } ?: return SearchForm()
        return SearchForm(
            text = f[0],
            author = f[1].ifEmpty { null },
            after = f[2].toLongOrNull()?.let(LocalDate::ofEpochDay),
            before = f[3].toLongOrNull()?.let(LocalDate::ofEpochDay),
            files = f[4].toBoolean(),
            pins = f[5].toBoolean(),
        )
    }

    // Dialogs.

    fun openPoll(channelId: String) = storePoll(channelId)

    fun closePoll() = storePoll(null)

    private fun storePoll(channelId: String?) {
        pollChannel = channelId
        saved[POLL] = channelId
    }

    fun openEvents(guildId: String) {
        eventsGuild = guildId
        saved[EVENTS] = guildId
        showPane(EventPane.Listing)
    }

    fun closeEvents() {
        eventsGuild = null
        saved[EVENTS] = null
    }

    fun showPane(next: EventPane) {
        eventPane = next
        saved[PANE] = when (next) {
            EventPane.Listing -> "list"
            EventPane.New -> "new"
            is EventPane.Edit -> "edit:" + next.eventId
        }
    }

    private fun restorePane(): EventPane {
        val raw = saved.get<String>(PANE) ?: return EventPane.Listing
        return when {
            raw == "new" -> EventPane.New
            raw.startsWith("edit:") -> EventPane.Edit(raw.removePrefix("edit:"))
            else -> EventPane.Listing
        }
    }

    /** `pick_cover`: null when the person cancelled. The picked copy goes once the core has its own. */
    suspend fun pickCover(guildId: String): Result<CroppedImage>? {
        val picked = try {
            platform.pickDocument(STORED_IMAGE_EXTENSIONS)
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            return Result.failure(error)
        }
        val path = picked ?: return null
        val result = core.prepareEventCover(guildId, path)
        val folder = File(path).parentFile
        if (folder != null && result.getOrNull()?.path != path && folder.name.startsWith("document-")) {
            withContext(Dispatchers.IO) { folder.deleteRecursively() }
        }
        return result
    }

    fun openBookmarks() = storeBookmarks(true)

    fun closeBookmarks() = storeBookmarks(false)

    private fun storeBookmarks(open: Boolean) {
        bookmarksOpen = open
        saved[BOOKMARKS] = open
    }

    // Bot commands.

    /** A command with no fields runs at once; one with fields opens its form, required choices on their first value. */
    fun press(guildId: String, channelId: String, botPubkey: String, command: BotCommand) {
        core.closeProfile()
        if (command.options.isEmpty()) {
            core.invokeCommand(guildId, channelId, botPubkey, command.id, emptyList())
            return
        }
        storeForm(CommandForm(botPubkey, command.id))
        storeValues(firstChoices(command))
        storePicked(emptyMap())
        commandError = null
    }

    fun editValue(optionId: String, value: String) = storeValues(commandValues + (optionId to value))

    fun editPicked(optionId: String, pubkeys: List<String>) = storePicked(commandPicked + (optionId to pubkeys))

    fun runCommand(guildId: String, channelId: String, command: BotCommand) {
        val form = commandForm ?: return
        buildArgs(command, commandValues, commandPicked)
            .onSuccess {
                core.invokeCommand(guildId, channelId, form.botPubkey, command.id, it)
                closeCommand()
            }
            .onFailure { commandError = it.message }
    }

    fun closeCommand() {
        storeForm(null)
        storeValues(emptyMap())
        storePicked(emptyMap())
        commandError = null
    }

    private fun storeForm(form: CommandForm?) {
        commandForm = form
        saved[FORM] = form?.let { arrayListOf(it.botPubkey, it.command) }
    }

    private fun restoreForm(): CommandForm? =
        saved.get<ArrayList<String>>(FORM)?.takeIf { it.size == 2 }?.let { CommandForm(it[0], it[1]) }

    private fun storeValues(values: Map<String, String>) {
        commandValues = values
        saved[VALUES] = values.flatMapTo(ArrayList<String>()) { (k, v) -> listOf(k, v) }
    }

    private fun restoreValues(): Map<String, String> =
        saved.get<ArrayList<String>>(VALUES)?.chunked(2)?.filter { it.size == 2 }?.associate { it[0] to it[1] }.orEmpty()

    private fun storePicked(picked: Map<String, List<String>>) {
        commandPicked = picked
        saved[PICKED] = picked.mapTo(ArrayList<String>()) { (k, keys) -> (listOf(k) + keys).joinToString(SEPARATOR) }
    }

    private fun restorePicked(): Map<String, List<String>> =
        saved.get<ArrayList<String>>(PICKED)?.associate { entry ->
            val parts = entry.split(SEPARATOR)
            parts.first() to parts.drop(1)
        }.orEmpty()

    private companion object {
        const val PANEL = "toolPanel"
        const val PANEL_CHANNEL = "toolChannel"
        const val SEARCH = "search"
        const val POLL = "pollChannel"
        const val EVENTS = "eventsGuild"
        const val PANE = "eventPane"
        const val BOOKMARKS = "bookmarks"
        const val FORM = "commandForm"
        const val VALUES = "commandValues"
        const val PICKED = "commandPicked"

        /** Not a hex key's character, nor an option id's in practice. */
        const val SEPARATOR = "\u0000"
    }
}
