package com.discordia.app.ui.workspace

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Guild
import com.discordia.app.model.LevelTier
import com.discordia.app.model.Leveling
import com.discordia.app.model.Member
import com.discordia.app.model.Presence
import com.discordia.app.model.memberLevelBadge
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.EmojiMark
import com.discordia.app.ui.components.PressPoint
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.trackPress

/** The Members page: `MembersPanel` under the phone's way back to the chat. */
@Composable
fun MembersPane(vm: WorkspaceViewModel, guild: Guild?, dmMode: Boolean, onBackToChat: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    Column(modifier.fillMaxSize().background(colors.panelSolid)) {
        Row(Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clickable(role = Role.Button, onClick = onBackToChat)
                    .padding(horizontal = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text("← " + t("Back to chat"), color = colors.accent, fontSize = 12.sp)
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Box(Modifier.weight(1f).fillMaxWidth()) {
            if (dmMode) DmProfilePanel(vm) else GuildMembers(vm, guild)
        }
    }
}

/** `DmProfilePanel`: the DM's peer, embedded, with no guild in it. */
@Composable
private fun DmProfilePanel(vm: WorkspaceViewModel) {
    val colors = Ember.colors
    val profile by vm.core.dmProfile.collectAsStateWithLifecycle()
    val card = profile
    if (card == null) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(t("Pick a conversation"), color = colors.textMuted, fontSize = 14.sp)
        }
        return
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(t("Profile"), color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        ProfileCardBody(
            card,
            embedded = true,
            onCopy = { vm.copy(card.pubkey) },
            onContact = { vm.core.setContact(card.pubkey, !card.isContact) },
            onMessage = {},
            modifier = Modifier.weight(1f),
        )
    }
}

/** `GuildMembersPanel`: the heading with the online count, then the sections. */
@Composable
private fun GuildMembers(vm: WorkspaceViewModel, guild: Guild?) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val members by vm.core.members.collectAsStateWithLifecycle()
    val roles by vm.core.roles.collectAsStateWithLifecycle()
    val rules = guild?.leveling ?: Leveling()
    val sections = remember(members, roles, rules) { memberSections(sortMembers(members, rules, roles), rules, roles) }
    var offlineOpen by rememberSaveable { mutableStateOf(false) }
    val onMenu: (Member, Offset) -> Unit = { member, at ->
        vm.show(Overlay.MemberMenu(member.pubkey, at, Overlay.MemberMenu.Mode.Menu))
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                t("Members"),
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.Bold,
                fontSize = 15.sp,
                modifier = Modifier.weight(1f).semantics { heading() },
            )
            Text(sections.onlineCount.toString(), color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp)
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(vertical = 12.dp)) {
            for (group in sections.online) {
                item(key = "head-" + group.key) {
                    val label = when {
                        group.role != null -> "${group.role.name} — ${group.members.size}"
                        group.tier != null -> "${group.tier.name} — ${group.members.size}"
                        else -> i18n.t("Online — {0}", group.members.size.toString())
                    }
                    SectionHeading(label, group.tier)
                }
                items(group.members, key = { "on-" + it.pubkey }) { member ->
                    MemberRow(member, rules, onProfile = vm.core::openProfile, onMenu = onMenu)
                }
            }
            if (sections.offline.isNotEmpty()) {
                item(key = "offline") {
                    OfflineToggle(i18n.t("Offline — {0}", sections.offline.size.toString()), offlineOpen) { offlineOpen = !offlineOpen }
                }
                if (offlineOpen) {
                    items(sections.offline, key = { "off-" + it.pubkey }) { member ->
                        MemberRow(member, rules, onProfile = vm.core::openProfile, onMenu = onMenu)
                    }
                }
            }
            if (members.isEmpty()) {
                item(key = "empty") {
                    Text(t("No members"), color = colors.textDim, fontSize = 12.sp, modifier = Modifier.padding(horizontal = 16.dp))
                }
            }
        }
    }
}

@Composable
private fun SectionHeading(label: String, tier: LevelTier?) {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 6.dp).semantics(mergeDescendants = true) { heading() },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        tier?.let { EmojiMark(it.emoji, it.emojiMedia, 11.dp) }
        Text(label.uppercase(), color = colors.textDim, fontFamily = MonoFamily, fontSize = 9.sp, letterSpacing = 0.18.em, maxLines = 1)
    }
}

/** The offline section starts folded, as `Section { collapsible }` does. */
@Composable
private fun OfflineToggle(label: String, open: Boolean, onToggle: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Button, onClick = onToggle)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(if (open) "▾" else "▸", color = colors.textDim, fontSize = 8.sp)
        Text(label.uppercase(), color = colors.textDim, fontFamily = MonoFamily, fontSize = 9.sp, letterSpacing = 0.18.em)
    }
}

/** `profiles::status_color`. */
@Composable
fun presenceColor(presence: Presence): Color {
    val colors = Ember.colors
    return when (presence) {
        Presence.Away -> colors.warn
        Presence.Dnd -> colors.danger
        Presence.Offline -> colors.textDim
        Presence.Online -> colors.success
    }
}

/** `MemberRow`: a tap opens the card; a long press opens the menu when there is something in it. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MemberRow(
    member: Member,
    rules: Leveling,
    onProfile: (String) -> Unit,
    onMenu: (Member, Offset) -> Unit,
) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val press = remember { PressPoint() }
    val holdable = opensMemberMenu(member)
    val hold: () -> Unit = { press.inRoot()?.let { onMenu(member, it) } }
    val level = memberLevelBadge(rules, member.xp)
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 4.dp)
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(8.dp))
            .trackPress(press)
            .combinedClickable(
                role = Role.Button,
                onClickLabel = if (member.isSelf) t("Click to view your profile") else t("Click to view profile"),
                onLongClickLabel = if (holdable) t("More") else null,
                onLongClick = if (holdable) hold else null,
                onClick = { onProfile(member.pubkey) },
            )
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        PresenceAvatar(member)
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    member.name,
                    color = if (member.online) colors.text else colors.textDim,
                    fontSize = 14.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (member.owner) NameIcon(DxIcons.Crown, t("Guild owner"))
                if (member.operator) NameIcon(DxIcons.Screen, t("Runs this server"))
                if (member.bot) Tag(t("Bot"), colors.accent, colors.accentSoft, t("Installed bot"))
                member.agent?.let {
                    Tag(t("AI"), colors.warn, colors.warn.copy(alpha = 0.15f), i18n.t("AI agent: what it reads is sent to {0} ({1})", it.provider, it.model))
                }
            }
            member.subtitle?.let {
                Text(
                    it,
                    color = if (member.subtitleIsActivity) colors.accent else colors.textDim,
                    fontSize = 10.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        when {
            member.voiceDeafened -> NameIcon(DxIcons.HeadphonesOff, t("Deafened"), colors.textDim)
            member.voiceMuted -> NameIcon(DxIcons.MicOff, t("Muted"), colors.textDim)
        }
        // Lv1 is where everyone starts; a named rank is drawn from the first, because the guild chose it.
        level?.let { Text("Lv$it", color = colors.textDim, fontSize = 10.sp, fontWeight = FontWeight.SemiBold) }
    }
}

@Composable
private fun PresenceAvatar(member: Member) {
    val colors = Ember.colors
    val tint = presenceColor(member.presence)
    val onMobile = member.online && member.mobile && member.presence == Presence.Online
    Box {
        Avatar(member.avatar, member.name, size = 28.dp, modifier = Modifier.alpha(if (member.online) 1f else 0.6f))
        if (onMobile) {
            val label = t("Online on mobile")
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .offset(x = 2.dp, y = 2.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(colors.panelSolid)
                    .semantics { contentDescription = label },
            ) {
                Icon(DxIcons.Smartphone, contentDescription = null, tint = tint, modifier = Modifier.size(width = 10.dp, height = 14.dp))
            }
        } else {
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .offset(x = 2.dp, y = 2.dp)
                    .size(10.dp)
                    .clip(CircleShape)
                    .background(colors.panelSolid)
                    .padding(2.dp)
                    .clip(CircleShape)
                    .background(tint),
            )
        }
    }
}

@Composable
private fun NameIcon(icon: ImageVector, description: String, tint: Color = Ember.colors.textMuted) {
    Icon(icon, contentDescription = description, tint = tint, modifier = Modifier.size(12.dp))
}

@Composable
fun Tag(label: String, color: Color, background: Color, description: String) {
    Text(
        label.uppercase(),
        color = color,
        fontSize = 8.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = 0.08.em,
        modifier = Modifier
            .clip(RoundedCornerShape(3.dp))
            .background(background)
            .padding(horizontal = 4.dp, vertical = 1.dp)
            .semantics { contentDescription = description },
    )
}
