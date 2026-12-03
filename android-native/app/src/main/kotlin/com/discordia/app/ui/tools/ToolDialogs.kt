package com.discordia.app.ui.tools

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority

/**
 * The poll, events, saved-messages and command dialogs, over every screen as `workspace.rs` and
 * `home.rs` mount them. A session's dialogs close with the session.
 */
@Composable
fun ToolDialogs(tools: ToolsViewModel, onImage: (String) -> Unit) {
    val core = tools.core
    val session by core.session.collectAsStateWithLifecycle()
    val identity by core.activeIdentity.collectAsStateWithLifecycle()
    val bookmarks by core.bookmarks.collectAsStateWithLifecycle()
    val inSession = session != null

    tools.pollChannel?.let { channelId ->
        if (!inSession) {
            LaunchedEffect(Unit) { tools.closePoll() }
        } else {
            BackEntry(BackPriority.OVERLAY) { tools.closePoll() }
            val rules = remember(core) { core.pollRules() }
            key(channelId) {
                PollDialog(
                    rules,
                    onPost = { question, answers, anonymous, multiple, changeable, duration ->
                        core.createPoll(channelId, question, answers, anonymous, multiple, changeable, duration)
                    },
                    onPosted = tools::closePoll,
                    onClose = tools::closePoll,
                )
            }
        }
    }

    tools.eventsGuild?.let { guildId ->
        if (!inSession) {
            LaunchedEffect(Unit) { tools.closeEvents() }
        } else {
            key(guildId) {
                val events by remember(guildId) { core.guildEvents(guildId) }.collectAsStateWithLifecycle()
                val pane = tools.eventPane
                BackEntry(BackPriority.OVERLAY) { if (pane == EventPane.Listing) tools.closeEvents() else tools.showPane(EventPane.Listing) }
                val actions = remember(tools, guildId) {
                    EventActions(
                        onPane = tools::showPane,
                        loadForm = { eventId -> core.eventForm(guildId, eventId) },
                        onSave = { eventId, form -> core.saveEvent(guildId, eventId, form) },
                        onDelete = { core.deleteEvent(guildId, it) },
                        pickCover = { tools.pickCover(guildId) },
                        onClose = tools::closeEvents,
                    )
                }
                EventsDialog(events, pane, actions)
            }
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
                    onRemove = { group, message -> core.removeBookmark(group.key, message.id) },
                    onJump = tools::jumpToSaved,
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
        if (!inSession) {
            LaunchedEffect(Unit) { tools.closeCommand() }
        } else {
            BackEntry(BackPriority.OVERLAY) { tools.closeCommand() }
            val actions = remember(tools) {
                CommandActions(
                    onValue = tools::editValue,
                    onMembers = tools::editMembers,
                    people = { query, picked -> tools.commandPeople(query, picked) },
                    onRun = tools::runCommand,
                    onClose = tools::closeCommand,
                )
            }
            tools.commandDialog?.let { dialog ->
                key(form) { CommandDialogView(dialog, tools.commandInputs, tools.commandError, tools.commandRunning, actions) }
            }
        }
    }
}
