package com.discordia.app.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.material3.Icon
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.semantics.onClick
import com.discordia.app.model.GlobalXp
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.ToneButton
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.ActivityInfo
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.ProfileCard
import com.discordia.app.model.Role as GuildRole
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.theme.colorMix
import com.discordia.app.media.PictureSource
import com.discordia.app.ui.chat.discriminator
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.PictureState
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.TouchTarget
import java.util.Locale
import kotlinx.coroutines.delay

/** `ProfileCard` as a sheet over everything: its handle, Back and its outside close it. */
@Composable
fun ProfileCardDialog(
    card: ProfileCard,
    onCopy: () -> Unit,
    onContact: () -> Unit,
    onMessage: () -> Unit,
    onClose: () -> Unit,
    embedded: Boolean = false,
    commands: @Composable () -> Unit = {},
) {
    // The card scrolls itself, so the sheet must not: a scroll inside a scroll has no height to fill.
    BottomSheet(onDismiss = onClose, scroll = false) {
        CardColumn(card, embedded, Ember.colors.panelSolid, onCopy, onContact, onMessage, Modifier, commands)
    }
}

/**
 * The card itself. [embedded] is a conversation's: no guild XP, no bot commands, no Message button,
 * because the conversation is already open beside it.
 */
@Composable
fun ProfileCardBody(
    card: ProfileCard,
    embedded: Boolean,
    onCopy: () -> Unit,
    onContact: () -> Unit,
    onMessage: () -> Unit,
    modifier: Modifier = Modifier,
    commands: @Composable () -> Unit = {},
) {
    val surface = Ember.colors.panel2
    CardColumn(card, embedded, surface, onCopy, onContact, onMessage, modifier.background(surface), commands)
}

/** [surface] is what the card lies on, so the avatar's ring can cut into the banner in that colour. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CardColumn(
    card: ProfileCard,
    embedded: Boolean,
    surface: Color,
    onCopy: () -> Unit,
    onContact: () -> Unit,
    onMessage: () -> Unit,
    modifier: Modifier,
    commands: @Composable () -> Unit,
) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val accent = remember(card.pubkey) { Fingerprint.signatureAccent(card.pubkey) }
    val signature = remember(card.pubkey) { Fingerprint.colorSignature(card.pubkey, 15).map { it.toColor() } }
    Column(modifier.verticalScroll(rememberScrollState())) {
        Banner(card.banner, accent)
        Column(
            Modifier.padding(start = 18.dp, end = 18.dp, bottom = 20.dp).pullUp(36.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(verticalAlignment = Alignment.Bottom) {
                Box(Modifier.clip(RoundedCornerShape(20.dp)).background(surface).padding(4.dp)) {
                    Avatar(card.avatar, card.name, size = 64.dp, modifier = Modifier.clip(RoundedCornerShape(16.dp)), fontSize = 26f)
                }
                Box(Modifier.weight(1f))
                VerifiedChip(Modifier.padding(bottom = 4.dp))
            }
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    val status = i18n.message(card.presence.wire)
                    Box(
                        Modifier
                            .align(Alignment.CenterVertically)
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(presenceColor(card.presence))
                            .semantics { contentDescription = status },
                    )
                    Text(
                        card.name,
                        color = accent,
                        fontFamily = DisplayFamily,
                        letterSpacing = DisplayTracking,
                        fontWeight = FontWeight.ExtraBold,
                        fontSize = 26.sp,
                        lineHeight = 30.sp,
                        modifier = Modifier.semantics { heading() },
                    )
                    Text(
                        "#" + discriminator(card.pubkey),
                        color = colors.textDim,
                        fontFamily = MonoFamily,
                        fontSize = 14.sp,
                        modifier = Modifier.align(Alignment.CenterVertically),
                    )
                }
                card.customStatus?.takeIf { it.isNotBlank() }?.let {
                    Text(it, color = colors.textMuted, fontSize = 14.sp, fontStyle = FontStyle.Italic)
                }
            }
            card.activity?.let { ActivityCard(it) }
            if (!card.isSelf) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!embedded) PrimaryButton(t("Message"), onClick = onMessage, modifier = Modifier.weight(1f), icon = DxIcons.Chat)
                    ContactButton(card.isContact, onContact, Modifier.weight(1f))
                }
            }
            card.bio?.let { Text(it, color = colors.textMuted, fontSize = 14.sp, lineHeight = 20.sp) }
            if (card.roles.isNotEmpty()) RoleChips(card.roles)
            val progress = card.progress.takeIf { !embedded }
            val global = card.global?.takeIf { it.xp > 0 }
            if (progress != null) {
                val rank = progress.rankColor?.let { Color(it) } ?: colors.accent
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Column(Modifier.semantics(mergeDescendants = true) {}, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                levelLabel(progress, i18n),
                                color = rank,
                                fontFamily = DisplayFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 15.sp,
                                modifier = Modifier.weight(1f),
                            )
                            Text(xpCount(progress, i18n), color = colors.textMuted, fontFamily = MonoFamily, fontSize = 11.sp)
                        }
                        LevelBar(progress.percent, rank)
                    }
                    FlowRow(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        if (global != null) AcrossServers(global)
                        Text(xpNext(progress, i18n), color = colors.textDim, fontSize = 11.5.sp, modifier = Modifier.align(Alignment.CenterVertically))
                    }
                }
            } else if (global != null) {
                AcrossServers(global)
            }
            if (!embedded) commands()
            KeyBox(card.pubkey, signature, onCopy)
        }
    }
}

/** `✓ Key verified` of `profiles.rs`: on every card there, so on every card here. */
@Composable
private fun VerifiedChip(modifier: Modifier = Modifier) {
    val colors = Ember.colors
    Row(
        modifier
            .clip(RoundedCornerShape(8.dp))
            .background(colorMix(colors.up, 0.14f, Color.Transparent, 0f))
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(DxIcons.Check, contentDescription = null, tint = colors.up, modifier = Modifier.size(13.dp))
        Text(t("Key verified"), color = colors.up, fontSize = 12.sp, fontWeight = FontWeight.Medium, maxLines = 1)
    }
}

@Composable
private fun LevelBar(percent: Int, fill: Color) {
    val colors = Ember.colors
    Box(Modifier.fillMaxWidth().height(8.dp).clip(CircleShape).background(colors.bg).border(1.dp, colors.edge, CircleShape)) {
        Box(Modifier.fillMaxWidth(percent.coerceIn(0, 100) / 100f).fillMaxHeight().clip(CircleShape).background(fill))
    }
}

// Deliberately quiet, and labelled: signed by the person it flatters and nobody else.
@Composable
private fun AcrossServers(global: GlobalXp) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(t("Across servers: {0}", globalLabel(global, i18n)), color = colors.textDim, fontSize = 11.5.sp)
        val note = t("Published by this key to Nostr and checked by nobody. It gates nothing.")
        Text(
            t("self-reported").uppercase(),
            color = colors.textMuted,
            fontFamily = MonoFamily,
            fontWeight = FontWeight.Medium,
            fontSize = 9.5.sp,
            letterSpacing = 0.06.em,
            modifier = Modifier
                .clip(RoundedCornerShape(4.dp))
                .background(colors.edge)
                .padding(horizontal = 5.dp, vertical = 1.dp)
                .semantics { contentDescription = note },
        )
    }
}

/** `ProfileBanner`: the picture, else (and until it draws) the key's accent fading into `--bg2`. */
@Composable
private fun Banner(picture: String?, accent: Color) {
    val colors = Ember.colors
    val source = remember(picture) { PictureSource.of(picture) }
    var shown by remember(source) { mutableStateOf(false) }
    Box(
        Modifier
            .fillMaxWidth()
            .height(96.dp)
            .background(colors.bg2)
            .drawBehind {
                if (!shown) {
                    drawRect(
                        Brush.linearGradient(
                            0f to accent,
                            0.8f to Color.Transparent,
                            start = Offset(size.width * 0.25f, 0f),
                            end = Offset(size.width * 0.75f, size.height),
                        ),
                    )
                }
            },
    ) {
        Picture(source, t("banner"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop) { shown = it is PictureState.Ready }
    }
}

/** The key as what a person recognises, its colours and its ends; the whole of it is a tap away. */
@Composable
private fun KeyBox(pubkey: String, signature: List<Color>, onCopy: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    var expanded by rememberSaveable(pubkey) { mutableStateOf(false) }
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.bg)
            .border(1.dp, colors.edge, shape)
            .padding(start = 12.dp, top = 4.dp, end = 4.dp, bottom = 12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SectionLabel(t("Public key"), Modifier.weight(1f))
            Row(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clip(RoundedCornerShape(12.dp))
                    .clickable(role = Role.Button, onClick = onCopy)
                    .padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Icon(DxIcons.Copy, contentDescription = null, tint = colors.accent, modifier = Modifier.size(16.dp))
                Text(t("Copy"), color = colors.accent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            }
            IconAction(
                if (expanded) DxIcons.ChevronUp else DxIcons.ChevronDown,
                if (expanded) t("Hide the full key") else t("Show the full key"),
                { expanded = !expanded },
            )
        }
        Row(Modifier.padding(end = 8.dp), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            for (c in signature) {
                Box(Modifier.weight(1f).height(7.dp).clip(CircleShape).background(c))
            }
        }
        Text(
            if (expanded) pubkey else Fingerprint.shortNpub(pubkey, head = 8, tail = 8),
            color = colors.textMuted,
            fontFamily = MonoFamily,
            fontSize = 11.5.sp,
            lineHeight = 18.sp,
            modifier = Modifier.padding(end = 8.dp),
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RoleChips(roles: List<GuildRole>) {
    val colors = Ember.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionLabel(t("Roles"))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (role in roles) {
                // The role's colour is the dot only: as text or fill it fights the theme.
                val tint = role.color?.let { Color(it) } ?: colors.textMuted
                val shape = RoundedCornerShape(9.dp)
                Row(
                    Modifier
                        .clip(shape)
                        .background(colors.bg)
                        .border(1.dp, colors.border, shape)
                        .padding(horizontal = 10.dp, vertical = 5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(Modifier.size(8.dp).clip(CircleShape).background(tint))
                    Text(role.name, color = colors.text, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                }
            }
        }
    }
}

/** `ActivityCard`: what they are doing, with a clock that runs while it is shown. */
@Composable
private fun ActivityCard(activity: ActivityInfo) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.bg)
            .border(1.dp, colors.edge, shape)
            .padding(12.dp),
    ) {
        SectionLabel(t(activity.kind.verb), Modifier.padding(bottom = 6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.size(48.dp).clip(RoundedCornerShape(8.dp)), contentAlignment = Alignment.Center) {
                Text("🎮", fontSize = 28.sp)
            }
            Column {
                Text(activity.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                activity.details?.let { Text(it, color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.padding(top = 2.dp)) }
                activity.state?.let { Text(it, color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.padding(top = 2.dp)) }
                activity.startedMillis?.let { Elapsed(it) }
            }
        }
    }
}

@Composable
private fun Elapsed(startedMillis: Long) {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(startedMillis) {
        while (true) {
            now = System.currentTimeMillis()
            delay(1_000)
        }
    }
    elapsedSince(startedMillis, now)?.let {
        Text(t("{0} elapsed", it), color = Ember.colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp, modifier = Modifier.padding(top = 4.dp))
    }
}

/** `elapsed_since`: `1:04:12` past the hour, `04:12` under it, nothing for a clock not started or in the future. */
fun elapsedSince(startedMillis: Long, nowMillis: Long): String? {
    if (startedMillis <= 0 || nowMillis < startedMillis) return null
    val total = (nowMillis - startedMillis) / 1000
    val h = total / 3600
    val m = (total % 3600) / 60
    val s = total % 60
    return if (h > 0) String.format(Locale.ROOT, "%d:%02d:%02d", h, m, s) else String.format(Locale.ROOT, "%02d:%02d", m, s)
}

/** `-mt-10`: drawn over what is above it, and the space it leaves is given back. */
private fun Modifier.pullUp(by: Dp): Modifier = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    val shift = by.roundToPx()
    layout(placeable.width, (placeable.height - shift).coerceAtLeast(0)) { placeable.place(0, -shift) }
}

@Composable
private fun ContactButton(isContact: Boolean, onToggle: () -> Unit, modifier: Modifier = Modifier) {
    val hint = if (isContact) {
        t("Remove from your Nostr contact list. This list is public.")
    } else {
        t("Add to your Nostr contact list, so they follow you to any server. This list is public.")
    }
    ToneButton(
        if (isContact) t("In contacts") else t("Add contact"),
        onClick = onToggle,
        // Names what the tap does for TalkBack; the button's own click supplies the action.
        modifier = modifier.semantics { onClick(label = hint, action = null) },
        icon = if (isContact) DxIcons.Check else DxIcons.UserPlus,
        minHeight = 54.dp,
    )
}
