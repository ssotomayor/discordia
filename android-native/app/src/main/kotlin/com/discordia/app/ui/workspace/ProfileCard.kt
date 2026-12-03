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
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.ui.draw.shadow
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
import androidx.compose.ui.text.style.TextAlign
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
import com.discordia.app.ui.components.Backdrop
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.TouchTarget
import java.util.Locale
import kotlinx.coroutines.delay

/** `ProfileCard` as the modal over everything: 22 rem wide, its outside closes it. */
@Composable
fun ProfileCardDialog(
    card: ProfileCard,
    onCopy: () -> Unit,
    onContact: () -> Unit,
    onMessage: () -> Unit,
    onClose: () -> Unit,
    commands: @Composable () -> Unit = {},
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(16.dp)
    Box(Modifier.fillMaxSize()) {
        Backdrop(dim = true, onDismiss = onClose)
        Box(
            Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).padding(16.dp),
            contentAlignment = Alignment.Center,
        ) {
            ProfileCardBody(
                card,
                embedded = false,
                onCopy = onCopy,
                onContact = onContact,
                onMessage = onMessage,
                commands = commands,
                modifier = Modifier
                    .widthIn(max = 352.dp)
                    .fillMaxWidth()
                    .shadow(24.dp, shape)
                    .clip(shape)
                    .border(1.dp, colors.edge, shape)
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {}),
            )
        }
    }
}

/**
 * The card itself. [embedded] is the DM panel's: no guild XP, no bot commands, no Message button,
 * because the conversation is already open beside it.
 */
@OptIn(ExperimentalLayoutApi::class)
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
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val accent = remember(card.pubkey) { Fingerprint.signatureAccent(card.pubkey) }
    val signature = remember(card.pubkey) { Fingerprint.colorSignature(card.pubkey, 15).map { it.toColor() } }
    Column(modifier.background(colors.panel2).verticalScroll(rememberScrollState())) {
        Banner(card.banner, accent)
        Column(Modifier.padding(start = 20.dp, end = 20.dp, bottom = 20.dp).pullUp(40.dp)) {
            Box(Modifier.clip(RoundedCornerShape(16.dp)).background(colors.panel2).padding(4.dp)) {
                Avatar(card.avatar, card.name, size = 80.dp, fontSize = 24f)
            }
            FlowRow(
                Modifier.padding(top = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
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
                    fontWeight = FontWeight.Bold,
                    fontSize = 24.sp,
                    modifier = Modifier.semantics { heading() },
                )
                Text(
                    "#" + discriminator(card.pubkey),
                    color = colors.textDim,
                    fontFamily = MonoFamily,
                    fontSize = 14.sp,
                    modifier = Modifier.align(Alignment.CenterVertically),
                )
                Text(
                    t("✓ Key verified"),
                    color = colors.up,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .align(Alignment.CenterVertically)
                        .clip(RoundedCornerShape(6.dp))
                        .background(colorMix(colors.up, 0.12f, Color.Transparent, 0f))
                        .padding(horizontal = 8.dp, vertical = 2.dp),
                )
            }
            card.customStatus?.takeIf { it.isNotBlank() }?.let {
                Text(it, color = colors.textMuted, fontSize = 14.sp, fontStyle = FontStyle.Italic, modifier = Modifier.padding(top = 4.dp))
            }
            card.activity?.let { ActivityCard(it) }
            KeyBox(card.pubkey, signature, onCopy)
            card.bio?.let {
                Text(it, color = colors.textMuted, fontSize = 14.sp, lineHeight = 20.sp, modifier = Modifier.padding(top = 12.dp))
            }
            if (card.roles.isNotEmpty()) RoleChips(card.roles)
            val progress = card.progress
            if (!embedded && progress != null) {
                Row(
                    Modifier.padding(top = 16.dp).semantics(mergeDescendants = true) {},
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        levelLabel(progress, i18n),
                        color = progress.rankColor?.let { Color(it) } ?: colors.accent,
                        fontFamily = DisplayFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 14.sp,
                    )
                    XpBar(progress.percent, Modifier.weight(1f).height(8.dp))
                    Text(xpCount(progress, i18n), color = colors.textDim, fontSize = 10.sp)
                }
                Text(
                    xpNext(progress, i18n),
                    color = colors.textDim,
                    fontSize = 10.sp,
                    textAlign = TextAlign.End,
                    modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                )
            }
            // Deliberately quiet, and labelled: signed by the person it flatters and nobody else.
            card.global?.takeIf { it.xp > 0 }?.let { global ->
                Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(t("Across servers: {0}", globalLabel(global, i18n)), color = colors.textMuted, fontSize = 10.sp)
                    val note = t("Published by this key to Nostr and checked by nobody. It gates nothing.")
                    Text(
                        t("self-reported").uppercase(),
                        color = colors.textDim,
                        fontSize = 9.sp,
                        letterSpacing = 0.08.em,
                        modifier = Modifier
                            .clip(RoundedCornerShape(3.dp))
                            .background(Color.White.copy(alpha = 0.04f))
                            .padding(horizontal = 6.dp, vertical = 1.dp)
                            .semantics { contentDescription = note },
                    )
                }
            }
            if (!embedded) commands()
            if (!card.isSelf) {
                ContactButton(card.isContact, onContact)
                if (!embedded) PrimaryButton(t("Message"), enabled = true, onClick = onMessage, modifier = Modifier.padding(top = 8.dp))
            }
        }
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

@Composable
private fun KeyBox(pubkey: String, signature: List<Color>, onCopy: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Column(
        Modifier
            .padding(top = 12.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.bg2)
            .border(1.dp, colors.edge, shape)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                t("Nostr public key").uppercase(),
                color = colors.textMuted,
                fontSize = 10.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 0.08.em,
                modifier = Modifier.weight(1f),
            )
            Box(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clickable(role = Role.Button, onClick = onCopy),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    t("Copy").uppercase(),
                    color = colors.accent,
                    fontSize = 10.sp,
                    letterSpacing = 0.08.em,
                    modifier = Modifier
                        .border(1.dp, colors.edge, RoundedCornerShape(6.dp))
                        .padding(horizontal = 8.dp, vertical = 2.dp),
                )
            }
        }
        Text(pubkey, color = colors.textMuted, fontFamily = MonoFamily, fontSize = 12.sp, lineHeight = 19.sp)
        Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for (c in signature) {
                Box(Modifier.weight(1f).height(8.dp).clip(CircleShape).background(c))
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RoleChips(roles: List<GuildRole>) {
    val colors = Ember.colors
    Column(Modifier.padding(top = 12.dp)) {
        Text(
            t("Roles").uppercase(),
            color = colors.textMuted,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 0.08.em,
            modifier = Modifier.padding(bottom = 6.dp),
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (role in roles) {
                val tint = role.color?.let { Color(it) } ?: colors.textMuted
                val shape = RoundedCornerShape(6.dp)
                Row(
                    Modifier
                        .clip(shape)
                        .background(colorMix(tint, 0.10f, Color.Transparent, 0f))
                        .border(1.dp, colorMix(tint, 0.45f, Color.Transparent, 0f), shape)
                        .padding(horizontal = 8.dp, vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(Modifier.size(8.dp).clip(CircleShape).background(tint))
                    Text(role.name, color = tint, fontSize = 12.sp)
                }
            }
        }
    }
}

/** `ActivityCard`: what they are doing, with a clock that runs while it is shown. */
@Composable
private fun ActivityCard(activity: ActivityInfo) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Column(
        Modifier
            .padding(top = 12.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.bg2)
            .border(1.dp, colors.edge, shape)
            .padding(12.dp),
    ) {
        Text(
            t(activity.kind.verb).uppercase(),
            color = colors.textMuted,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 0.08.em,
            modifier = Modifier.padding(bottom = 6.dp),
        )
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
private fun ContactButton(isContact: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val hint = if (isContact) {
        t("Remove from your Nostr contact list. This list is public.")
    } else {
        t("Add to your Nostr contact list, so they follow you to any server. This list is public.")
    }
    Box(
        Modifier
            .padding(top = 16.dp)
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(shape)
            .border(1.dp, colors.border, shape)
            .clickable(role = Role.Button, onClickLabel = hint, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(if (isContact) t("✓ In your contacts") else t("+ Add contact"), color = colors.textMuted, fontSize = 12.sp)
    }
}
