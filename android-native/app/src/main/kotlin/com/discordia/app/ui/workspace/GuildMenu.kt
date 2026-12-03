package com.discordia.app.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.Guild
import com.discordia.app.model.Member
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.PopupButton
import com.discordia.app.ui.components.PopupButtons
import com.discordia.app.ui.components.PopupItem
import com.discordia.app.ui.components.PopupMenu
import com.discordia.app.ui.components.PopupNote
import com.discordia.app.ui.components.TouchTarget

/** What the guild menu asks of the workspace; Integrations opens with the apps step (#566). */
class GuildMenuActions(
    val onMode: (Overlay.GuildMenu.Mode) -> Unit,
    val onInvite: () -> Unit,
    val onAccent: () -> Unit,
    val onSettings: () -> Unit,
    val onRoles: () -> Unit,
    val onMute: (Boolean) -> Unit,
    val onDefault: (Boolean) -> Unit,
    val onTransfer: (String) -> Unit,
    val onDelete: () -> Unit,
    val onLeave: () -> Unit,
    val onClose: () -> Unit,
)

/** `GuildsSidebar`'s context menu and its confirm steps, at the press. */
@Composable
fun GuildMenu(
    guild: Guild,
    at: Offset,
    mode: Overlay.GuildMenu.Mode,
    candidates: suspend () -> List<Member>,
    actions: GuildMenuActions,
) {
    val colors = Ember.colors
    PopupMenu(at, onDismiss = actions.onClose, minWidth = 176.dp) {
        when (mode) {
            Overlay.GuildMenu.Mode.Menu -> MenuItems(guild, actions)
            Overlay.GuildMenu.Mode.Delete -> {
                PopupNote(t("Delete \"{0}\"? This can't be undone.", guild.name))
                PopupButtons {
                    PopupButton(t("Delete"), colors.danger, bordered = true, onClick = actions.onDelete)
                    PopupButton(t("Cancel"), colors.textDim, bordered = false, onClick = actions.onClose)
                }
            }
            Overlay.GuildMenu.Mode.Leave -> {
                PopupNote(t("Leave \"{0}\"? You can rejoin later if it's public (or with an invite).", guild.name))
                PopupButtons {
                    PopupButton(t("Leave"), colors.danger, bordered = true, onClick = actions.onLeave)
                    PopupButton(t("Cancel"), colors.textDim, bordered = false, onClick = actions.onClose)
                }
            }
            Overlay.GuildMenu.Mode.Transfer -> TransferPicker(guild.id, candidates, actions)
        }
    }
}

@Composable
private fun MenuItems(guild: Guild, actions: GuildMenuActions) {
    val colors = Ember.colors
    for (item in guildMenuItems(guild)) {
        when (item) {
            GuildMenuItem.Invite -> PopupItem(t("Invite people"), colors.accent, actions.onInvite)
            GuildMenuItem.Accent -> AccentItem(guild.accent?.let { Color(it) } ?: colors.accent, actions.onAccent)
            GuildMenuItem.Settings -> PopupItem(t("Guild settings"), onClick = actions.onSettings)
            GuildMenuItem.Integrations -> PopupItem(t("Integrations"), onClick = actions.onClose)
            GuildMenuItem.Mute -> PopupItem(if (guild.muted) t("Unmute server") else t("Mute server")) {
                actions.onMute(!guild.muted)
            }
            GuildMenuItem.Default -> PopupItem(
                if (guild.can.isDefault) t("Unset server default") else t("Make server default"),
            ) { actions.onDefault(!guild.can.isDefault) }
            GuildMenuItem.Roles -> PopupItem(t("Roles"), onClick = actions.onRoles)
            GuildMenuItem.Transfer -> PopupItem(t("Transfer ownership"), colors.warn) {
                actions.onMode(Overlay.GuildMenu.Mode.Transfer)
            }
            GuildMenuItem.Delete -> PopupItem(t("Delete guild"), colors.danger) {
                actions.onMode(Overlay.GuildMenu.Mode.Delete)
            }
            GuildMenuItem.Leave -> PopupItem(t("Leave guild"), colors.danger) {
                actions.onMode(Overlay.GuildMenu.Mode.Leave)
            }
        }
    }
}

@Composable
private fun AccentItem(swatch: Color, onClick: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(4.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(t("Guild accent"), color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.weight(1f))
        Box(Modifier.size(24.dp).clip(RoundedCornerShape(4.dp)).background(swatch).border(1.dp, colors.border, RoundedCornerShape(4.dp)))
    }
}

/** `TransferPicker`: the guild's people but me and the bots; the crown moves only on the confirm. */
@Composable
private fun TransferPicker(guildId: String, candidates: suspend () -> List<Member>, actions: GuildMenuActions) {
    val colors = Ember.colors
    val people = rememberSaveableList(guildId) { candidates().filter { !it.bot && !it.isSelf } }
    var chosen by rememberSaveable(guildId) { mutableStateOf<String?>(null) }
    PopupNote(t("Hand this guild to… (you keep membership, they get the crown)"))
    if (people?.isEmpty() == true) {
        PopupNote(t("No other members yet."), color = colors.textDim)
    }
    Column(Modifier.fillMaxWidth()) {
        for (person in people.orEmpty()) {
            val picked = chosen == person.first
            Box(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TouchTarget)
                    .clip(RoundedCornerShape(4.dp))
                    .clickable(role = Role.RadioButton) { chosen = person.first }
                    .semantics { selected = picked }
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(
                    person.second,
                    color = if (picked) colors.warn else colors.text,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
    val pick = people?.firstOrNull { it.first == chosen }
    if (pick != null) {
        Box(Modifier.fillMaxWidth().padding(top = 4.dp).heightIn(min = 1.dp).background(colors.border))
        PopupButtons {
            PopupButton(t("Transfer to {0}", pick.second), colors.warn, bordered = true) { actions.onTransfer(pick.first) }
            PopupButton(t("Cancel"), colors.textDim, bordered = false, onClick = actions.onClose)
        }
    }
}

/** Key and name pairs read once, so a member arriving does not shuffle a list being picked from; null until read. */
@Composable
private fun rememberSaveableList(key: String, read: suspend () -> List<Member>): List<Pair<String, String>>? {
    var saved by rememberSaveable(key, saver = StringListSaver) { mutableStateOf(emptyList()) }
    var loaded by rememberSaveable(key) { mutableStateOf(false) }
    LaunchedEffect(key) {
        if (!loaded) {
            saved = read().flatMap { listOf(it.pubkey, it.name) }
            loaded = true
        }
    }
    return if (loaded) saved.chunked(2).map { it[0] to it[1] } else null
}
