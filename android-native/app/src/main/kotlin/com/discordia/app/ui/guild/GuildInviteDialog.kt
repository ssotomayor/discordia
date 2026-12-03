package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.t
import com.discordia.app.model.GuildInvite
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading

/** `InviteDialog`: the two steps a friend takes, the server's address and the guild's code. */
@Composable
fun GuildInviteDialog(core: Core, guildId: String, onCopy: (String) -> Boolean, onClose: () -> Unit) {
    LaunchedEffect(guildId) { core.openGuildInvite(guildId) }
    val invite by remember(guildId) { core.guildInvite(guildId) }.collectAsStateWithLifecycle()
    var copied by rememberSaveable(guildId) { mutableStateOf<String?>(null) }
    val copy: (String, String) -> Unit = { what, text -> if (onCopy(text)) copied = what }
    val current = invite
    if (current == null) {
        LaunchedEffect(Unit) { onClose() }
        return
    }
    val colors = Ember.colors
    ModalCard(onDismiss = onClose, maxWidth = 352.dp) {
        ModalHeading(t("Invite people to {0}", current.guildName), color = colors.text) {
            IconAction(DxIcons.Close, t("Close"), onClose, tint = colors.textDim, iconSize = 16.dp)
        }
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            AddressStep(current, copied, copy)
            CodeStep(current, copied, copy)
        }
        ModalFooter {
            ModalButton(t("Close"), colors.textMuted, outlined = false, onClick = onClose)
            current.message?.let { message ->
                ModalButton(
                    if (copied == COPIED_MESSAGE) t("Copied") else t("Copy invite message"),
                    colors.accent,
                    outlined = true,
                ) { copy(COPIED_MESSAGE, message) }
            }
        }
    }
}

private const val COPIED_MESSAGE = "message"
private const val COPIED_CODE = "code"

@Composable
private fun AddressStep(invite: GuildInvite, copied: String?, copy: (String, String) -> Unit) {
    val colors = Ember.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        StepLabel(t("1. Server address"))
        if (invite.addresses.isEmpty()) {
            val hint = if (invite.selfHosted) {
                t("Only this machine can reach this server. Turn on direct connections or publish it to a rendezvous from the home screen.")
            } else {
                t("You reached this server on this machine only. Ask its operator for the address friends use.")
            }
            Text(hint, color = colors.warn, fontSize = 11.sp, lineHeight = 17.sp)
        }
        invite.addresses.forEachIndexed { i, address ->
            val what = if (i == 0) "address" else "share"
            CopyRow(address, copied == what) { copy(what, address) }
        }
        StepHint(t("They paste it into Add a server, beside the guild list."))
    }
}

@Composable
private fun CodeStep(invite: GuildInvite, copied: String?, copy: (String, String) -> Unit) {
    val colors = Ember.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        StepLabel(t("2. Invite code"))
        val code = invite.code
        if (code != null) {
            CopyRow(code, copied == COPIED_CODE) { copy(COPIED_CODE, code) }
        } else {
            Text(t("Fetching the invite code…"), color = colors.textDim, fontSize = 11.sp)
        }
        val where = t("Then the + below the guilds → Explore → Have an invite code?")
        StepHint(if (invite.`public`) where + t(" This guild is public, so they can also find it under Explore.") else where)
    }
}

@Composable
private fun StepLabel(text: String) {
    Text(text.uppercase(), color = Ember.colors.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.08.em)
}

@Composable
private fun StepHint(text: String) {
    Text(text, color = Ember.colors.textDim, fontSize = 10.5.sp, lineHeight = 16.sp)
}

/** `CopyRow`: the value in mono, cut to one line, and its copy button turning to a check. */
@Composable
fun CopyRow(value: String, copied: Boolean, onCopy: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape).background(colors.panel2).border(1.dp, colors.border, shape).padding(start = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(value, color = colors.text, fontFamily = MonoFamily, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
        IconAction(
            if (copied) DxIcons.Check else DxIcons.Copy,
            if (copied) t("Copied") else t("Copy"),
            onCopy,
            tint = if (copied) colors.accent else colors.textDim,
            iconSize = 14.dp,
        )
    }
}
