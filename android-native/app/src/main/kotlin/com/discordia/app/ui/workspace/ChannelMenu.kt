package com.discordia.app.ui.workspace

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.discordia.app.i18n.t
import com.discordia.app.model.Channel
import com.discordia.app.model.DividerStyle
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.PopupButton
import com.discordia.app.ui.components.PopupButtons
import com.discordia.app.ui.components.PopupItem
import com.discordia.app.ui.components.PopupMenu
import com.discordia.app.ui.components.PopupNote

class ChannelMenuActions(
    val onMode: (Overlay.ChannelMenu.Mode) -> Unit,
    val onInvite: () -> Unit,
    val onMute: (Boolean) -> Unit,
    val onAccess: () -> Unit,
    val onMove: (String) -> Unit,
    val onReadOnly: (Boolean) -> Unit,
    val onMarkdown: (Boolean) -> Unit,
    val onSave: (name: String, topic: String?, divider: DividerStyle?) -> Unit,
    val onDelete: () -> Unit,
    val onClose: () -> Unit,
)

/** `ChannelMenuPopover`: the menu, the name-and-topic form, and the delete confirm, at the press. */
@Composable
fun ChannelMenu(
    channel: Channel,
    at: Offset,
    mode: Overlay.ChannelMenu.Mode,
    order: List<Channel>,
    canManage: Boolean,
    canInvite: Boolean,
    actions: ChannelMenuActions,
) {
    val colors = Ember.colors
    PopupMenu(at, onDismiss = actions.onClose) {
        when (mode) {
            Overlay.ChannelMenu.Mode.Menu -> MenuItems(channel, order, canManage, canInvite, actions)
            Overlay.ChannelMenu.Mode.Edit -> EditForm(channel, actions)
            Overlay.ChannelMenu.Mode.ConfirmDelete -> {
                PopupNote(
                    if (channel.kind.isDivider) {
                        t("Delete this divider?")
                    } else {
                        t("Delete #{0}? Its messages are gone for good.", channel.name)
                    },
                )
                PopupButtons {
                    PopupButton(t("Delete"), colors.danger, bordered = true, onClick = actions.onDelete)
                    PopupButton(t("Cancel"), colors.textDim, bordered = false, onClick = actions.onClose)
                }
            }
        }
    }
}

@Composable
private fun MenuItems(channel: Channel, order: List<Channel>, canManage: Boolean, canInvite: Boolean, actions: ChannelMenuActions) {
    val colors = Ember.colors
    val (above, below) = neighbours(order, channel.id)
    val items = channelMenuItems(channel.kind, canManage, canInvite, hasAbove = above != null, hasBelow = below != null)
    for (item in items) {
        when (item) {
            ChannelMenuItem.InviteToVoice -> PopupItem(t("Invite to voice by DM"), onClick = actions.onInvite)
            ChannelMenuItem.Mute -> PopupItem(if (channel.ownMute) t("Unmute channel") else t("Mute channel")) {
                actions.onMute(!channel.ownMute)
            }
            ChannelMenuItem.WhoCanSee -> PopupItem(t("Who can see this…"), onClick = actions.onAccess)
            ChannelMenuItem.Edit -> PopupItem(if (channel.kind.isDivider) t("Edit divider") else t("Edit name & topic")) {
                actions.onMode(Overlay.ChannelMenu.Mode.Edit)
            }
            ChannelMenuItem.MoveUp -> PopupItem(t("Move up")) { above?.let(actions.onMove) }
            ChannelMenuItem.MoveDown -> PopupItem(t("Move down")) { below?.let(actions.onMove) }
            ChannelMenuItem.ReadOnly -> PopupItem(if (channel.readOnly) t("🔓 Make writable") else t("🔒 Make read-only")) {
                actions.onReadOnly(!channel.readOnly)
            }
            ChannelMenuItem.Markdown -> PopupItem(if (channel.markdown) t("Turn off markdown") else t("Allow markdown")) {
                actions.onMarkdown(!channel.markdown)
            }
            ChannelMenuItem.Delete -> PopupItem(if (channel.kind.isDivider) t("Delete divider") else t("Delete channel"), colors.danger) {
                actions.onMode(Overlay.ChannelMenu.Mode.ConfirmDelete)
            }
        }
    }
}

/**
 * The menu's edit form: a divider's name and style, or a channel's name and topic. The topic's
 * emoji picker (`TopicEmojiPicker`) comes with the emoji picker's step.
 */
@Composable
private fun EditForm(channel: Channel, actions: ChannelMenuActions) {
    var name by rememberSaveable(channel.id) { mutableStateOf(channel.name) }
    var topic by rememberSaveable(channel.id) { mutableStateOf(channel.topic.orEmpty()) }
    var style by rememberSaveable(channel.id) { mutableStateOf(channel.divider.name) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    val save = {
        val trimmed = name.trim()
        if (trimmed.isNotEmpty()) {
            val about = topic.trim()
            actions.onSave(
                trimmed,
                about.ifEmpty { null },
                if (channel.kind.isDivider) DividerStyle.valueOf(style) else null,
            )
        }
        actions.onClose()
    }
    Column(
        Modifier.width(240.dp).padding(horizontal = 8.dp, vertical = 6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        DxTextField(
            value = name,
            onValueChange = { name = it.take(CHANNEL_NAME_MAX) },
            modifier = Modifier.focusRequester(focus),
            fontSize = 12f,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { save() }),
        )
        if (channel.kind.isDivider) {
            DividerStylePicker(DividerStyle.valueOf(style)) { style = it.name }
        } else {
            DxTextField(
                value = topic,
                onValueChange = { topic = it.codePointPrefix(TOPIC_MAX_CHARS) },
                placeholder = t("Topic (optional)"),
                fontSize = 12f,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { save() }),
            )
        }
        PopupButtons {
            PopupButton(t("Save"), Ember.colors.accent, bordered = true, onClick = save)
        }
    }
}

/** The server's `sanitize::TOPIC` counts characters, not UTF-16 units. */
private fun String.codePointPrefix(max: Int): String =
    if (codePointCount(0, length) <= max) this else substring(0, offsetByCodePoints(0, max))
