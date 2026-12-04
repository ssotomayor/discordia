package com.discordia.app.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.Guild
import com.discordia.app.model.Member
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.ButtonTone
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.PictureState
import com.discordia.app.media.PictureSource
import com.discordia.app.ui.components.RowChevron
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.SwitchRow
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.components.TouchTarget

/** What the guild sheet asks of the workspace. */
class GuildSheetActions(
    val onMode: (Overlay.GuildMenu.Mode) -> Unit,
    val onInvite: () -> Unit,
    val onNewChannel: () -> Unit,
    val onAccent: () -> Unit,
    val onSettings: () -> Unit,
    val onIntegrations: () -> Unit,
    val onMute: (Boolean) -> Unit,
    val onDefault: (Boolean) -> Unit,
    val onTransfer: (String) -> Unit,
    val onDelete: () -> Unit,
    val onLeave: () -> Unit,
    val onClose: () -> Unit,
)

/**
 * `GuildsSidebar`'s menu as a sheet: what you can do in the guild, how it behaves for you, its
 * management, then the ways out. The confirm steps replace the list in the same sheet.
 */
@Composable
fun GuildSheet(
    guild: Guild,
    mode: Overlay.GuildMenu.Mode,
    candidates: suspend () -> List<Member>,
    actions: GuildSheetActions,
) {
    BottomSheet(onDismiss = actions.onClose) {
        Header(guild)
        when (mode) {
            Overlay.GuildMenu.Mode.Menu -> Items(guild, actions)
            Overlay.GuildMenu.Mode.Delete -> Confirm(
                t("Delete \"{0}\"? This can't be undone.", guild.name),
                t("Delete"),
                onConfirm = actions.onDelete,
                onCancel = { actions.onMode(Overlay.GuildMenu.Mode.Menu) },
            )
            Overlay.GuildMenu.Mode.Leave -> Confirm(
                t("Leave \"{0}\"? You can rejoin later if it's public (or with an invite).", guild.name),
                t("Leave"),
                onConfirm = actions.onLeave,
                onCancel = { actions.onMode(Overlay.GuildMenu.Mode.Menu) },
            )
            Overlay.GuildMenu.Mode.Transfer -> TransferPicker(guild.id, candidates, actions)
        }
    }
}

@Composable
private fun Header(guild: Guild) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    Row(
        Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(44.dp).clip(shape).background(colors.bg2).border(1.dp, colors.border, shape), contentAlignment = Alignment.Center) {
            val source = remember(guild.iconImage) { PictureSource.of(guild.iconImage) }
            var shown by remember(source) { mutableStateOf(false) }
            if (!shown) {
                Text(guild.icon ?: Fingerprint.initials(guild.name), color = colors.text, fontFamily = MonoFamily, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
            }
            Picture(source, null, Modifier.matchParentSize(), contentScale = ContentScale.Crop, still = true) {
                shown = it is PictureState.Ready
            }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                guild.name,
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.Bold,
                fontSize = 17.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() },
            )
            if (guild.can.owner) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    Icon(DxIcons.Crown, contentDescription = null, tint = colors.warn, modifier = Modifier.size(13.dp))
                    SectionLabel(t("You own this guild"))
                }
            }
        }
    }
}

@Composable
private fun Items(guild: Guild, actions: GuildSheetActions) {
    val colors = Ember.colors
    val items = guildMenuItems(guild)
    val newChannel = guild.can.manageChannels
    if (GuildMenuItem.Invite in items || newChannel) {
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (GuildMenuItem.Invite in items) {
                ToneButton(t("Invite"), actions.onInvite, Modifier.weight(1f), tone = ButtonTone.Soft, icon = DxIcons.UserPlus, minHeight = 56.dp)
            }
            if (newChannel) {
                ToneButton(t("New channel"), actions.onNewChannel, Modifier.weight(1f), icon = DxIcons.Plus, minHeight = 56.dp)
            }
        }
    }
    SectionLabel(t("For you"), Modifier.padding(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 2.dp))
    SwitchRow(t("Mute this guild"), guild.muted, actions.onMute, Modifier.padding(horizontal = 6.dp), icon = DxIcons.BellOff, minHeight = 52.dp)
    if (GuildMenuItem.Accent in items) {
        GroupedRow(t("Guild accent"), Modifier.padding(horizontal = 6.dp), icon = DxIcons.Palette, minHeight = 52.dp, onClick = actions.onAccent) {
            val swatch = RoundedCornerShape(8.dp)
            Box(Modifier.size(26.dp).clip(swatch).background(guild.accent?.let { Color(it) } ?: colors.accent).border(1.dp, colors.borderStrong, swatch))
        }
    }
    if (GuildMenuItem.Default in items) {
        SwitchRow(
            t("Default on this server"),
            guild.can.isDefault,
            actions.onDefault,
            Modifier.padding(horizontal = 6.dp),
            icon = DxIcons.Star,
            subtitle = t("Opens first when you connect"),
            minHeight = 52.dp,
        )
    }
    if (GuildMenuItem.Settings in items || GuildMenuItem.Integrations in items) {
        Rule()
        SectionLabel(t("Manage"), Modifier.padding(start = 20.dp, end = 20.dp, top = 6.dp, bottom = 2.dp))
        if (GuildMenuItem.Settings in items) {
            GroupedRow(t("Guild settings"), Modifier.padding(horizontal = 6.dp), icon = DxIcons.Sliders, minHeight = 52.dp, onClick = actions.onSettings) { RowChevron() }
        }
        if (GuildMenuItem.Integrations in items) {
            GroupedRow(t("Apps & integrations"), Modifier.padding(horizontal = 6.dp), icon = DxIcons.Apps, minHeight = 52.dp, onClick = actions.onIntegrations) { RowChevron() }
        }
    }
    val exits = items.filter { it == GuildMenuItem.Transfer || it == GuildMenuItem.Delete || it == GuildMenuItem.Leave }
    if (exits.isNotEmpty()) Rule()
    for (item in exits) {
        when (item) {
            GuildMenuItem.Transfer -> GroupedRow(
                t("Transfer ownership") + "…",
                Modifier.padding(horizontal = 6.dp),
                icon = DxIcons.Swap,
                color = colors.warn,
                iconTint = colors.warn,
                minHeight = 52.dp,
                onClick = { actions.onMode(Overlay.GuildMenu.Mode.Transfer) },
            )
            GuildMenuItem.Delete -> GroupedRow(
                t("Delete guild") + "…",
                Modifier.padding(horizontal = 6.dp),
                icon = DxIcons.Trash,
                color = colors.danger,
                iconTint = colors.danger,
                minHeight = 52.dp,
                onClick = { actions.onMode(Overlay.GuildMenu.Mode.Delete) },
            )
            else -> GroupedRow(
                t("Leave guild") + "…",
                Modifier.padding(horizontal = 6.dp),
                icon = DxIcons.LogOut,
                color = colors.danger,
                iconTint = colors.danger,
                minHeight = 52.dp,
                onClick = { actions.onMode(Overlay.GuildMenu.Mode.Leave) },
            )
        }
    }
}

@Composable
private fun Rule() {
    Box(Modifier.padding(horizontal = 20.dp, vertical = 6.dp).fillMaxWidth().height(1.dp).background(Ember.colors.edge))
}

@Composable
private fun Confirm(question: String, confirm: String, onConfirm: () -> Unit, onCancel: () -> Unit) {
    val colors = Ember.colors
    Column(Modifier.padding(start = 20.dp, end = 20.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(question, color = colors.text, fontSize = 14.5.sp, lineHeight = 21.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ToneButton(t("Cancel"), onCancel, Modifier.weight(1f), minHeight = 54.dp)
            ToneButton(confirm, onConfirm, Modifier.weight(1f), tone = ButtonTone.Danger, minHeight = 54.dp)
        }
    }
}

/** `TransferPicker`: the guild's people but me and the bots; the crown moves only on the confirm. */
@Composable
private fun TransferPicker(guildId: String, candidates: suspend () -> List<Member>, actions: GuildSheetActions) {
    val colors = Ember.colors
    val people = rememberSaveableList(guildId) { candidates().filter { !it.bot && !it.isSelf } }
    var chosen by rememberSaveable(guildId) { mutableStateOf<String?>(null) }
    Column(Modifier.padding(start = 20.dp, end = 20.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(t("Hand this guild to… (you keep membership, they get the crown)"), color = colors.textMuted, fontSize = 13.sp, lineHeight = 19.sp)
        if (people?.isEmpty() == true) {
            Text(t("No other members yet."), color = colors.textDim, fontSize = 13.sp)
        }
        Column(Modifier.fillMaxWidth().selectableGroup()) {
            for (person in people.orEmpty()) {
                val picked = chosen == person.first
                Row(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(min = TouchTarget)
                        .clip(RoundedCornerShape(10.dp))
                        .then(if (picked) Modifier.background(colors.accentSoft) else Modifier)
                        .selectable(selected = picked, role = Role.RadioButton) { chosen = person.first }
                        .padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(person.second, color = if (picked) colors.warn else colors.text, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        val pick = people?.firstOrNull { it.first == chosen }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ToneButton(t("Cancel"), { actions.onMode(Overlay.GuildMenu.Mode.Menu) }, Modifier.weight(1f), minHeight = 54.dp)
            if (pick != null) {
                ToneButton(t("Transfer to {0}", pick.second), { actions.onTransfer(pick.first) }, Modifier.weight(1f), tone = ButtonTone.Danger, minHeight = 54.dp)
            }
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
