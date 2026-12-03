package com.discordia.app.ui.you

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.BlobServers
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.CodeField
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.FieldAction
import com.discordia.app.ui.components.FieldShape
import com.discordia.app.ui.components.FullPage
import com.discordia.app.ui.components.PageHeader
import com.discordia.app.ui.components.RadioList
import com.discordia.app.ui.components.RadioOption
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.profile.SavedEmojiSection
import com.discordia.app.ui.components.TouchTarget
import kotlinx.coroutines.launch

/** Where this account's pictures go: saved emoji linked from DMs, and encrypted DM images. */
@Composable
internal fun FileServersPage(core: Core, onBack: () -> Unit) {
    val servers by core.blobServers.collectAsStateWithLifecycle()
    FullPage {
        PageHeader(t("File servers"), onBack, subtitle = t("Saved emoji · emoji in DMs · encrypted DM images"))
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.widthIn(max = 706.dp).fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 20.dp),
                verticalArrangement = Arrangement.spacedBy(22.dp),
            ) {
                SavedEmojiSection(core)
                EmojiServer(servers, core::setEmojiServer, core::addEmojiServer, core::removeBlobServer)
                DmFileServer(servers, core::setDmFileServer, core::addDmFileServer)
            }
        }
    }
}

private fun blobHost(url: String) = url.removePrefix("https://")

/** A handful of servers reads better as a list; a long one keeps its dropdown. */
@Composable
private fun ServerChoice(current: String?, options: List<Pair<String?, String>>, description: String, onPick: (String?) -> Unit) {
    if (options.size <= 5) {
        RadioList(options.map { RadioOption(it.first, it.second) }, selected = current, onSelect = onPick)
        return
    }
    val colors = Ember.colors
    var open by remember { mutableStateOf(false) }
    val shown = options.firstOrNull { it.first == current }?.second ?: options.last().second
    Box {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .clip(FieldShape)
                .background(colors.panel2)
                .border(1.dp, colors.borderStrong, FieldShape)
                .clickable(role = Role.DropdownList) { open = true }
                .semantics { contentDescription = "$description: $shown" }
                .padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(shown, color = colors.text, fontFamily = MonoFamily, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Icon(DxIcons.ChevronDown, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(20.dp))
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.background(colors.panelSolid)) {
            for ((value, label) in options) {
                DropdownMenuItem(
                    text = { Text(label, color = colors.text, fontFamily = MonoFamily, fontSize = 13.sp) },
                    onClick = {
                        open = false
                        onPick(value)
                    },
                    modifier = Modifier.heightIn(min = TouchTarget),
                )
            }
        }
    }
}

/** `BlobServerField`: where saved emoji pictures go so a DM can link them. */
@Composable
private fun EmojiServer(servers: BlobServers, onPick: (String?) -> Unit, onAdd: suspend (String) -> Result<Unit>, onRemove: (String) -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var draft by rememberSaveable { mutableStateOf("") }
    var note by rememberSaveable { mutableStateOf<String?>(null) }
    val current = servers.emoji
    val off = t("Off — inside the message")
    val scope = rememberCoroutineScope()
    val add = {
        scope.launch {
            onAdd(draft).onSuccess {
                draft = ""
                note = null
            }.onFailure { note = it.message }
        }
        Unit
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Emoji in DMs"))
        Text(
            t("Your saved emoji's pictures upload here so a DM can link them. Off: only small pictures fit inside the message; large ones go as text."),
            color = colors.textMuted,
            fontSize = 12.5.sp,
            lineHeight = 18.sp,
        )
        ServerChoice(
            current,
            servers.choices.map<String, Pair<String?, String>> { it to blobHost(it) } + (null to off),
            description = t("Emoji in DMs"),
            onPick = {
                onPick(it)
                note = null
            },
        )
        current?.takeIf { it in servers.added }?.let { url ->
            ToneButton(t("Remove this server from the list"), { onRemove(url) }, Modifier.fillMaxWidth())
        }
        AddServer(draft, { draft = it }, add)
        note?.let { Text(i18n.message(it), color = colors.textMuted, fontSize = 12.sp, lineHeight = 17.sp) }
    }
}

/** `FileServerField`: the Blossom server encrypted DM pictures upload to. */
@Composable
private fun DmFileServer(servers: BlobServers, onPick: (String?) -> Unit, onAdd: suspend (String) -> Result<Unit>) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var custom by rememberSaveable { mutableStateOf("") }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val off = t("Off")
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Encrypted DM images — file server"))
        Text(
            t("Images are encrypted before uploading. Maximum 10 MiB per image. The server must accept encrypted binary files."),
            color = colors.textMuted,
            fontSize = 12.5.sp,
            lineHeight = 18.sp,
        )
        ServerChoice(
            servers.dmFiles,
            listOf<Pair<String?, String>>(null to off) + servers.choices.map { it to blobHost(it) },
            description = t("File server"),
            onPick = onPick,
        )
        AddServer(custom, { custom = it }) {
            scope.launch {
                onAdd(custom)
                    .onSuccess {
                        custom = ""
                        error = null
                    }
                    .onFailure { error = it.message }
            }
        }
        error?.let { key(it) { Text(i18n.message(it), color = colors.danger, fontSize = 12.sp, lineHeight = 17.sp) } }
    }
}

@Composable
private fun AddServer(value: String, onChange: (String) -> Unit, onAdd: () -> Unit) {
    CodeField(
        value,
        onChange,
        placeholder = t("https://blossom.example"),
        label = t("File server"),
        mono = true,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onAdd() }),
    ) {
        FieldAction(DxIcons.Plus, t("Add"), onAdd, enabled = value.isNotBlank(), filled = true)
    }
}
