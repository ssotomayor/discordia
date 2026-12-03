package com.discordia.app.ui.tools

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.BotCommandRow
import com.discordia.app.model.BotCommands
import com.discordia.app.model.CommandDialog
import com.discordia.app.model.CommandInput
import com.discordia.app.model.CommandPerson
import com.discordia.app.model.MessageRow
import com.discordia.app.model.SavedMessage
import com.discordia.app.model.SearchQuery
import com.discordia.app.model.SearchResults
import com.discordia.app.ui.chat.STORED_IMAGE_EXTENSIONS
import java.io.File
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

/** A command whose dialog is open. */
data class CommandForm(val guildId: String, val botPubkey: String, val commandId: String)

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

    var search by mutableStateOf(unpackSearch(saved.get<ArrayList<String>>(SEARCH)))
        private set
    var results by mutableStateOf<SearchResults?>(null)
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
    var commandInputs by mutableStateOf(unpackInputs(saved.get<ArrayList<String>>(INPUTS)))
        private set

    /** The core's reading of [commandInputs]; null until the first answer. */
    var commandDialog by mutableStateOf<CommandDialog?>(null)
        private set
    var commandError by mutableStateOf<String?>(null)
        private set
    var commandRunning by mutableStateOf(false)
        private set
    private var dialogJob: Job? = null

    init {
        if (commandForm != null) refreshDialog()
    }

    // The header's tools.

    /** `toggle`: the same button closes it; Pinned asks for the pins as it opens. */
    fun toggle(channelId: String, next: ToolPanel) {
        if (panelChannel != channelId) resetPanel(channelId)
        val opening = panel != next
        storePanel(if (opening) next else null)
        toolError = null
        if (opening && next == ToolPanel.Pins) runSearch(channelId, 0, onlyPins = true)
        if (opening && next == ToolPanel.Files) core.openChatTools(channelId)
    }

    fun closePanel() = storePanel(null)

    fun editSearch(next: SearchQuery) {
        search = next
        saved[SEARCH] = packSearch(next)
    }

    /** The last request's results go at once, as a new request id hides them. */
    fun runSearch(channelId: String, offset: Int, onlyPins: Boolean) {
        val query = search
        searchJob?.cancel()
        toolError = null
        results = null
        searching = true
        searchJob = viewModelScope.launch {
            val answer = if (onlyPins) core.pinnedMessages(channelId, offset) else core.searchMessages(channelId, query, offset)
            answer
                .onSuccess { results = it }
                .onFailure { toolError = it.message ?: it.toString() }
            searching = false
        }
    }

    /** A result's time: the conversation jumps to it, and the panel closes. */
    fun jumpToResult(row: MessageRow) {
        jump(row.channelId, row.id, row.createdAtMillis)
        storePanel(null)
    }

    /** The core pages back only in the selected conversation. */
    private fun jump(channelId: String, messageId: String, atMillis: Long) {
        if (core.selection.value.channelId != channelId) core.selectChannel(channelId)
        core.jumpToMessage(channelId, messageId, atMillis)
    }

    private fun resetPanel(channelId: String) {
        searchJob?.cancel()
        storePanel(null)
        panelChannel = channelId
        saved[PANEL_CHANNEL] = channelId
        editSearch(SearchQuery())
        results = null
        searching = false
        toolError = null
    }

    private fun storePanel(next: ToolPanel?) {
        panel = next
        saved[PANEL] = next?.name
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

    /** `pick_cover`: the `data:` URL the form keeps, or null when the person cancelled. */
    suspend fun pickCover(guildId: String): Result<String>? {
        val picked = try {
            platform.pickDocument(STORED_IMAGE_EXTENSIONS)
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            return Result.failure(error)
        }
        val path = picked ?: return null
        val result = core.eventCover(guildId, path)
        val folder = File(path).parentFile
        if (folder != null && folder.name.startsWith("document-")) {
            withContext(Dispatchers.IO) { folder.deleteRecursively() }
        }
        return result
    }

    fun openBookmarks() = storeBookmarks(true)

    fun closeBookmarks() = storeBookmarks(false)

    /** A saved message's time: its conversation opens on it, and the dialog closes. */
    fun jumpToSaved(channelId: String, message: SavedMessage) {
        jump(channelId, message.id, message.createdAtMillis)
        storeBookmarks(false)
    }

    private fun storeBookmarks(open: Boolean) {
        bookmarksOpen = open
        saved[BOOKMARKS] = open
    }

    // Bot commands.

    /** A command with no fields runs at once; one with fields opens its dialog on the core's defaults. */
    fun press(guildId: String, commands: BotCommands, command: BotCommandRow) {
        if (command.fields.isEmpty()) {
            val channelId = commands.channelId ?: return
            viewModelScope.launch { core.invokeCommand(guildId, channelId, commands.botPubkey, command.id, emptyList()) }
            return
        }
        core.closeProfile()
        val form = CommandForm(guildId, commands.botPubkey, command.id)
        storeForm(form)
        storeInputs(emptyList())
        commandDialog = null
        commandError = null
        dialogJob?.cancel()
        dialogJob = viewModelScope.launch {
            val first = core.commandDialog(guildId, form.botPubkey, form.commandId, emptyList()).getOrNull()
            if (first == null) {
                closeCommand()
                return@launch
            }
            storeInputs(first.defaults)
            refreshDialog()
        }
    }

    fun editValue(fieldId: String, value: String) = edit(inputOf(commandInputs, fieldId).copy(value = value))

    fun editMembers(fieldId: String, members: List<String>) = edit(inputOf(commandInputs, fieldId).copy(members = members))

    private fun edit(next: CommandInput) {
        storeInputs(withInput(commandInputs, next))
        commandError = null
        refreshDialog()
    }

    /** A Members field's search, without those already [picked]. */
    suspend fun commandPeople(query: String, picked: List<String>): List<CommandPerson> {
        val form = commandForm ?: return emptyList()
        return core.commandPeople(form.guildId, query, picked)
    }

    private fun refreshDialog() {
        val form = commandForm ?: return
        val inputs = commandInputs
        dialogJob?.cancel()
        dialogJob = viewModelScope.launch {
            core.commandDialog(form.guildId, form.botPubkey, form.commandId, inputs)
                .onSuccess { dialog ->
                    if (dialog == null) {
                        closeCommand()
                    } else {
                        commandDialog = dialog
                    }
                }
                .onFailure { commandError = it.message ?: it.toString() }
        }
    }

    /** Run: a refusal stays in the dialog; success closes it. */
    fun runCommand() {
        val form = commandForm ?: return
        val channelId = commandDialog?.channelId ?: return
        if (commandRunning) return
        commandRunning = true
        commandError = null
        val inputs = commandInputs
        viewModelScope.launch {
            core.invokeCommand(form.guildId, channelId, form.botPubkey, form.commandId, inputs)
                .onSuccess { closeCommand() }
                .onFailure { commandError = it.message ?: it.toString() }
            commandRunning = false
        }
    }

    fun closeCommand() {
        dialogJob?.cancel()
        storeForm(null)
        storeInputs(emptyList())
        commandDialog = null
        commandError = null
    }

    private fun storeForm(form: CommandForm?) {
        commandForm = form
        saved[FORM] = form?.let { arrayListOf(it.guildId, it.botPubkey, it.commandId) }
    }

    private fun restoreForm(): CommandForm? =
        saved.get<ArrayList<String>>(FORM)?.takeIf { it.size == 3 }?.let { CommandForm(it[0], it[1], it[2]) }

    private fun storeInputs(inputs: List<CommandInput>) {
        commandInputs = inputs
        saved[INPUTS] = packInputs(inputs)
    }

    private companion object {
        const val PANEL = "toolPanel"
        const val PANEL_CHANNEL = "toolChannel"
        const val SEARCH = "search"
        const val POLL = "pollChannel"
        const val EVENTS = "eventsGuild"
        const val PANE = "eventPane"
        const val BOOKMARKS = "bookmarks"
        const val FORM = "commandForm"
        const val INPUTS = "commandInputs"
    }
}
