package com.discordia.app.ui.tools

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.model.BotCommandSet
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.ui.workspace.npubOf

/**
 * The poll, events, saved-messages and command dialogs, over every screen as `workspace.rs` and
 * `home.rs` mount them. A session's dialogs close with the session.
 */
@Composable
fun ToolDialogs(tools: ToolsViewModel, onImage: (String) -> Unit) {
    val core = tools.core
    val session by core.session.collectAsStateWithLifecycle()
    val identity by core.activeIdentity.collectAsStateWithLifecycle()
    val events by core.guildEvents.collectAsStateWithLifecycle()
    val channels by core.channels.collectAsStateWithLifecycle()
    val members by core.members.collectAsStateWithLifecycle()
    val selection by core.selection.collectAsStateWithLifecycle()
    val bookmarks by core.bookmarks.collectAsStateWithLifecycle()
    val commands by core.botCommands.collectAsStateWithLifecycle()
    val inSession = session != null

    tools.pollChannel?.let { channelId ->
        if (!inSession) {
            LaunchedEffect(Unit) { tools.closePoll() }
        } else {
            BackEntry(BackPriority.OVERLAY) { tools.closePoll() }
            key(channelId) {
                PollDialog(
                    onPost = { question, options, anonymous, multiple, changeable, duration ->
                        core.createPoll(channelId, question, options, anonymous, multiple, changeable, duration)
                        tools.closePoll()
                    },
                    onClose = tools::closePoll,
                )
            }
        }
    }

    tools.eventsGuild?.let { guildId ->
        if (!inSession) {
            LaunchedEffect(Unit) { tools.closeEvents() }
        } else if (events.guildId == guildId) {
            val pane = tools.eventPane
            BackEntry(BackPriority.OVERLAY) { if (pane == EventPane.Listing) tools.closeEvents() else tools.showPane(EventPane.Listing) }
            val actions = remember(tools, guildId) {
                EventActions(
                    onPane = tools::showPane,
                    onSave = { eventId, draft -> core.saveGuildEvent(guildId, eventId, draft) },
                    onDelete = { core.deleteGuildEvent(guildId, it) },
                    pickCover = { tools.pickCover(guildId) },
                    onClose = tools::closeEvents,
                )
            }
            key(guildId) { EventsDialog(events, channels, pane, actions) }
        }
    }

    if (tools.bookmarksOpen) {
        if (identity == null) {
            LaunchedEffect(Unit) { tools.closeBookmarks() }
        } else {
            BackEntry(BackPriority.OVERLAY) { tools.closeBookmarks() }
            BookmarksDialog(
                bookmarks,
                BookmarkActions(
                    onRemove = { core.removeBookmark(it.conversation, it.id) },
                    onRetry = core::reloadBookmarks,
                    onImage = {
                        tools.closeBookmarks()
                        onImage(it)
                    },
                    onClose = tools::closeBookmarks,
                ),
            )
        }
    }

    tools.commandForm?.let { form ->
        val set: BotCommandSet? = commands.firstOrNull { it.botPubkey == form.botPubkey }
        val command = set?.commands?.firstOrNull { it.id == form.command }
        val guildId = selection.guildId
        if (!inSession) {
            LaunchedEffect(Unit) { tools.closeCommand() }
        } else if (set != null && command != null && guildId != null) {
            val channel = commandChannel(selection, channels)
            val people = remember(members) { members.filter { !it.bot }.map { Person(it.pubkey, it.name, npubOf(it.pubkey)) } }
            BackEntry(BackPriority.OVERLAY) { tools.closeCommand() }
            key(form) {
                CommandDialog(
                    set,
                    command,
                    channel?.name,
                    people,
                    tools.commandValues,
                    tools.commandPicked,
                    tools.commandError,
                    CommandActions(
                        onValue = tools::editValue,
                        onPicked = tools::editPicked,
                        onRun = { channel?.let { tools.runCommand(guildId, it.id, command) } },
                        onClose = tools::closeCommand,
                    ),
                )
            }
        }
    }
}
