package com.discordia.app.ui.social

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Contact
import com.discordia.app.model.DmRow
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.PressPoint
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.trackPress
import com.discordia.app.ui.workspace.pubkeyFromInput
import java.time.ZoneId

private enum class SocialTab { Direct, Friends, Requests }

/** `SocialPanel`: conversations, contacts and requests, and a box that finds one or starts one by key. */
@Composable
fun SocialPanel(core: Core, onClose: () -> Unit, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    var filter by rememberSaveable { mutableStateOf("") }
    var tab by rememberSaveable { mutableStateOf(SocialTab.Direct) }
    var menu by remember { mutableStateOf<DmMenuAt?>(null) }
    var origin by remember { mutableStateOf(Offset.Zero) }
    val requests by core.dmRequests.collectAsStateWithLifecycle()

    Box(modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() }) {
        Column(Modifier.fillMaxSize()) {
            Column(Modifier.padding(start = 18.dp, end = 18.dp, top = 20.dp, bottom = 14.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        t("Social"),
                        color = colors.text,
                        fontFamily = DisplayFamily,
                        letterSpacing = DisplayTracking,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 17.sp,
                        modifier = Modifier.weight(1f).semantics { heading() },
                    )
                    val close = t("Close")
                    Box(
                        Modifier
                            .size(TouchTarget)
                            .clickable(role = Role.Button, onClickLabel = close, onClick = onClose)
                            .semantics { contentDescription = close },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("✕", color = colors.textDim, fontSize = 13.sp)
                    }
                }
                SearchBox(filter, onChange = { filter = it }) {
                    // A typed name is not a failed key, so only a key that parses does anything.
                    pubkeyFromInput(filter.trim()).onSuccess { peer ->
                        core.startDm(peer)
                        filter = ""
                        onOpen()
                    }
                }
                Row(
                    Modifier
                        .padding(top = 10.dp)
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(colors.panel2)
                        .border(1.dp, colors.edge, RoundedCornerShape(10.dp))
                        .padding(3.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    // `Chip`'s labels are not run through the catalog in the Dioxus client either.
                    Chip(t("Direct"), tab == SocialTab.Direct) { tab = SocialTab.Direct }
                    Chip(t("Friends"), tab == SocialTab.Friends) { tab = SocialTab.Friends }
                    Chip(if (requests > 0) t("Requests") + " $requests" else t("Requests"), tab == SocialTab.Requests) { tab = SocialTab.Requests }
                }
            }
            Column(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(start = 10.dp, end = 10.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                when (tab) {
                    SocialTab.Requests -> RequestList(core, onOpen)
                    SocialTab.Friends -> Friends(core, onOpen)
                    SocialTab.Direct -> Direct(core, filter, onOpen) { menu = it }
                }
            }
        }
        menu?.let { at ->
            DmMenu(core, at.channelId, at.at - origin) { menu = null }
        }
    }
}

/** Where a row was long-pressed, as `DmMenu::at` keeps the context menu's point. */
internal data class DmMenuAt(val channelId: String, val at: Offset)

@Composable
private fun SearchBox(value: String, onChange: (String) -> Unit, onEnter: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(10.dp)
    BasicTextField(
        value = value,
        onValueChange = onChange,
        modifier = Modifier
            .padding(top = 12.dp)
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape),
        singleLine = true,
        textStyle = TextStyle(color = colors.text, fontSize = 13.sp),
        cursorBrush = SolidColor(colors.accent),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
        keyboardActions = KeyboardActions(onGo = { onEnter() }),
        decorationBox = { field ->
            Row(Modifier.padding(horizontal = 12.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("⌕", color = colors.textDim, fontSize = 13.sp, modifier = Modifier.padding(end = 8.dp))
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty()) Text(t("Search, or paste an npub…"), color = colors.textDim, fontSize = 13.sp)
                    field()
                }
            }
        },
    )
}

@Composable
private fun RowScope.Chip(label: String, on: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    Text(
        label,
        color = if (on) colors.accentStrong else colors.textDim,
        fontSize = 12.5.sp,
        fontWeight = FontWeight.SemiBold,
        textAlign = TextAlign.Center,
        maxLines = 1,
        modifier = Modifier
            .weight(1f)
            .clip(RoundedCornerShape(7.dp))
            .background(if (on) colors.accentSoft else Color.Transparent)
            .clickable(role = Role.Tab, onClick = onClick)
            .semantics { selected = on }
            .padding(vertical = 15.dp),
    )
}

@Composable
private fun EmptyNote(text: String) {
    Text(text, color = Ember.colors.textDim, fontSize = 12.5.sp, lineHeight = 20.sp, modifier = Modifier.padding(horizontal = 10.dp, vertical = 12.dp))
}

@Composable
private fun Friends(core: Core, onOpen: () -> Unit) {
    val contacts by core.contacts.collectAsStateWithLifecycle()
    val me by core.activeIdentity.collectAsStateWithLifecycle()
    val shown = contacts.filter { it.pubkey != me?.pubkey }
    if (shown.isEmpty()) EmptyNote(t("No contacts yet."))
    for (contact in shown) {
        key(contact.pubkey) {
            ContactRow(contact) {
                core.startDm(contact.pubkey)
                onOpen()
            }
        }
    }
}

@Composable
private fun ContactRow(contact: Contact, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(10.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Avatar(contact.avatar, contact.name, size = 34.dp)
        Text(
            contact.name,
            color = Ember.colors.textMuted,
            fontSize = 12.5.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(start = 10.dp),
        )
    }
}

@Composable
private fun Direct(core: Core, filter: String, onOpen: () -> Unit, onMenu: (DmMenuAt) -> Unit) {
    val dms by core.dms.collectAsStateWithLifecycle()
    val selection by core.selection.collectAsStateWithLifecycle()
    val shown = remember(dms, filter) { byRecency(dms).filter { matchesFilter(it, filter) } }
    val zone = remember { ZoneId.systemDefault() }
    if (shown.isEmpty()) EmptyNote(t("No conversations yet. Paste someone's npub above — no server needed."))
    for (row in shown) {
        key(row.channelId) {
            ConversationRow(
                row,
                active = row.channelId == selection.channelId,
                zone = zone,
                onOpen = {
                    core.openDm(row.channelId)
                    onOpen()
                },
                onMenu = { at -> onMenu(DmMenuAt(row.channelId, at)) },
            )
        }
    }
}

/** A conversation: who, the last thing said and when, and how many are unread. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ConversationRow(row: DmRow, active: Boolean, zone: ZoneId, onOpen: () -> Unit, onMenu: (Offset) -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val press = remember { PressPoint() }
    val muted = t("Muted")
    val preview = row.last?.let { last ->
        when (val p = previewOf(last)) {
            is DmPreview.Call -> i18n.t(p.label)
            is DmPreview.Image -> if (p.mine) t("You: {0}", t("📎 image")) else t("📎 image")
            is DmPreview.Text -> if (p.mine) t("You: {0}", p.body) else p.body
        }
    }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) colors.panel2 else Color.Transparent)
            .trackPress(press)
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = if (row.muted) t("Unmute this conversation") else t("Mute this conversation"),
                onLongClick = { press.inRoot()?.let(onMenu) },
                onClick = onOpen,
            )
            .semantics { selected = active }
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Avatar(row.avatar, row.name, size = 34.dp)
        Column(Modifier.weight(1f).padding(start = 10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    row.name,
                    color = colors.text,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .alpha(if (row.muted) 0.6f else 1f)
                        .then(if (row.muted) Modifier.semantics { contentDescription = "${row.name}, $muted" } else Modifier),
                )
                Box(Modifier.weight(1f))
                row.last?.let {
                    Text(clockTime(it.atMillis, zone), color = colors.textDim, fontSize = 11.sp, modifier = Modifier.padding(start = 8.dp))
                }
            }
            preview?.let {
                Text(it, color = colors.textMuted, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 2.dp))
            }
        }
        if (row.unread > 0) UnreadBadge(row.unread)
    }
}

@Composable
private fun UnreadBadge(count: Int) {
    Box(
        Modifier
            .padding(start = 8.dp)
            .sizeIn(minWidth = 20.dp, minHeight = 20.dp)
            .clip(CircleShape)
            .background(Ember.colors.accent)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(count.toString(), color = Ember.colors.onAccent, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
    }
}
