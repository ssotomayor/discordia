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
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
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
import com.discordia.app.model.rankColor
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.EmojiMark
import com.discordia.app.ui.components.PageHeader
import com.discordia.app.ui.components.PressPoint
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.trackPress

/** The Members page: who is here, by role or rank, with the offline folded under them. */
@Composable
fun MembersPane(vm: WorkspaceViewModel, guild: Guild?, onBackToChat: () -> Unit, modifier: Modifier = Modifier) {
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
    Column(modifier.fillMaxSize().background(colors.bg)) {
        PageHeader(t("Members"), onBackToChat, backLabel = t("Back to chat")) {
            val online = i18n.t("{0} online", sections.onlineCount.toString())
            Row(
                Modifier.padding(end = 12.dp).semantics(mergeDescendants = true) { contentDescription = "$online · ${members.size}" },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                Box(Modifier.size(7.dp).clip(CircleShape).background(colors.up))
                Text(online, color = colors.up, fontFamily = MonoFamily, fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1)
                Text("· ${members.size}", color = colors.textMuted, fontFamily = MonoFamily, fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1)
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp)) {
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
                    Text(t("No members"), color = colors.textDim, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 10.dp, vertical = 16.dp))
                }
            }
        }
    }
}

@Composable
private fun SectionHeading(label: String, tier: LevelTier?) {
    Row(
        Modifier.fillMaxWidth().padding(start = 10.dp, end = 10.dp, top = 14.dp, bottom = 6.dp).semantics(mergeDescendants = true) { heading() },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        tier?.let { EmojiMark(it.emoji, it.emojiMedia, 16.dp) }
        SectionLabel(label, color = Ember.colors.textMuted)
    }
}

/** The offline section starts folded, as `Section { collapsible }` does. */
@Composable
private fun OfflineToggle(label: String, open: Boolean, onToggle: () -> Unit) {
    val colors = Ember.colors
    Column {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .clip(RoundedCornerShape(12.dp))
                .clickable(role = Role.Button, onClick = onToggle)
                .semantics {
                    if (open) {
                        collapse {
                            onToggle()
                            true
                        }
                    } else {
                        expand {
                            onToggle()
                            true
                        }
                    }
                }
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(if (open) DxIcons.ChevronDown else DxIcons.ChevronRight, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(20.dp))
            SectionLabel(label)
        }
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
            .heightIn(min = 56.dp)
            .clip(RoundedCornerShape(12.dp))
            .trackPress(press)
            .combinedClickable(
                role = Role.Button,
                onClickLabel = if (member.isSelf) t("Click to view your profile") else t("Click to view profile"),
                onLongClickLabel = if (holdable) t("More") else null,
                onLongClick = if (holdable) hold else null,
                onClick = { onProfile(member.pubkey) },
            )
            .padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        PresenceAvatar(member)
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    member.name,
                    color = rankColor(rules, member.xp)?.let { Color(it).copy(alpha = if (member.online) 1f else 0.6f) }
                        ?: if (member.online) colors.text else colors.textDim,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (member.bot) Tag(t("Bot"), colors.textMuted, colors.edge, t("Installed bot"))
                member.agent?.let {
                    Tag(t("AI"), colors.warn, colors.warn.copy(alpha = 0.15f), i18n.t("AI agent: what it reads is sent to {0} ({1})", it.provider, it.model))
                }
            }
            member.subtitle?.let {
                Text(
                    it,
                    color = if (member.subtitleIsActivity) colors.accent else colors.textDim,
                    fontSize = 11.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (member.owner) NameIcon(DxIcons.Crown, t("Guild owner"), colors.warn)
        if (member.operator) NameIcon(DxIcons.Screen, t("Runs this server"))
        when {
            member.voiceDeafened -> NameIcon(DxIcons.HeadphonesOff, t("Deafened"), colors.textDim)
            member.voiceMuted -> NameIcon(DxIcons.MicOff, t("Muted"), colors.textDim)
        }
        // Lv1 is where everyone starts; a named rank is drawn from the first, because the guild chose it.
        level?.let { Text("Lv$it", color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp, fontWeight = FontWeight.Medium) }
    }
}

@Composable
private fun PresenceAvatar(member: Member) {
    val colors = Ember.colors
    val tint = presenceColor(member.presence)
    val onMobile = member.online && member.mobile && member.presence == Presence.Online
    Box {
        Avatar(member.avatar, member.name, size = 38.dp, fontSize = 15f, corner = 11.dp, modifier = Modifier.alpha(if (member.online) 1f else 0.6f))
        if (onMobile) {
            val label = t("Online on mobile")
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .offset(x = 2.dp, y = 2.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(colors.bgSolid)
                    .semantics { contentDescription = label },
            ) {
                Icon(DxIcons.Smartphone, contentDescription = null, tint = tint, modifier = Modifier.size(width = 11.dp, height = 15.dp))
            }
        } else {
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .offset(x = 2.dp, y = 2.dp)
                    .size(11.dp)
                    .clip(CircleShape)
                    .background(colors.bgSolid)
                    .padding(2.dp)
                    .clip(CircleShape)
                    .background(tint),
            )
        }
    }
}

@Composable
private fun NameIcon(icon: ImageVector, description: String, tint: Color = Ember.colors.textMuted) {
    Icon(icon, contentDescription = description, tint = tint, modifier = Modifier.size(17.dp))
}

@Composable
fun Tag(label: String, color: Color, background: Color, description: String) {
    Text(
        label.uppercase(),
        color = color,
        fontFamily = MonoFamily,
        fontSize = 9.5.sp,
        lineHeight = 13.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .clip(RoundedCornerShape(4.dp))
            .background(background)
            .padding(horizontal = 5.dp, vertical = 1.dp)
            .semantics { contentDescription = description },
    )
}
