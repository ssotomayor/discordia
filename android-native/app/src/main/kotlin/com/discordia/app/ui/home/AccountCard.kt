package com.discordia.app.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.BlobServers
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.Identity
import com.discordia.app.model.truncateUsername
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.Disclosure
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.TouchTarget
import kotlinx.coroutines.launch

/** `IdentityCard`: who this account is, its phrase, its backup and where its pictures go. */
@Composable
fun AccountCard(vm: AccountViewModel, identity: Identity, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val core = vm.core
    DisposableEffect(vm) { onDispose { vm.reset() } }
    val shape = RoundedCornerShape(16.dp)
    Column(
        modifier
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.edge, shape)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        NameRow(identity, onRename = core::rename, onSignOut = core::signOut)
        val signature = remember(identity.pubkey) { Fingerprint.colorSignature(identity.pubkey, 16).map { it.toColor() } }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for (c in signature) Box(Modifier.weight(1f).height(8.dp).clip(RoundedCornerShape(50)).background(c))
        }
        Text(t("This color signature is derived from your public key. Nobody else has it."), color = colors.textDim, fontSize = 11.sp)
        RecoveryPhrase(vm, identity.hasPhrase)
        if (core.googleDriveAvailable) GoogleBackup(vm, identity.hasPhrase)
        val servers by core.blobServers.collectAsStateWithLifecycle()
        BlobServerField(servers, core::setEmojiServer, core::addEmojiServer, core::removeBlobServer)
        FileServerField(servers, core::setDmFileServer, core::addDmFileServer)
        var keyFile by remember(identity.pubkey) { mutableStateOf<String?>(null) }
        LaunchedEffect(identity.pubkey) { keyFile = core.identityFilePath() }
        keyFile?.let { path ->
            Disclosure(summary = { Text(t("Identity file location"), color = colors.textDim, fontSize = 10.sp) }) {
                SelectionContainer { Text(path, color = colors.textMuted, fontFamily = MonoFamily, fontSize = 10.sp) }
            }
        }
    }
}

@Composable
private fun NameRow(identity: Identity, onRename: (String) -> Unit, onSignOut: () -> Unit) {
    val colors = Ember.colors
    var editing by rememberSaveable { mutableStateOf(false) }
    var draft by rememberSaveable { mutableStateOf(identity.displayName) }
    val save = {
        val name = draft.trim()
        if (name.isNotEmpty()) onRename(name)
        editing = false
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Avatar(identity.avatar, identity.displayName, size = 44.dp, fontSize = 18f)
        Column(Modifier.weight(1f)) {
            if (editing) {
                DxTextField(
                    draft,
                    { draft = truncateUsername(it) },
                    fontSize = 14f,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { save() }),
                )
            } else {
                Text(
                    buildAnnotatedString {
                        append(identity.displayName)
                        withStyle(SpanStyle(color = colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp, fontWeight = FontWeight.Normal)) {
                            append("  #" + Fingerprint.discriminator(identity.pubkey))
                        }
                    },
                    color = colors.text,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            SelectionContainer {
                Text(identity.npub, color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        if (editing) {
            MiniButton(t("save"), colors.accent, onClick = save)
        } else {
            MiniButton(t("edit"), colors.textMuted, description = t("Rename — your pubkey stays the same")) {
                draft = identity.displayName
                editing = true
            }
        }
        MiniButton(t("sign out"), colors.textMuted, description = t("Sign out. The key stays on this machine — the setup screen lists it again."), onClick = onSignOut)
    }
}

/** The card's small uppercase bordered buttons, 48 dp to touch. */
@Composable
private fun MiniButton(label: String, color: Color, description: String? = null, enabled: Boolean = true, bordered: Boolean = true, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Box(
        Modifier
            .sizeIn(minHeight = TouchTarget)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (description != null) Modifier.semantics { contentDescription = "$label. $description" } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label.uppercase(),
            color = if (enabled) color else color.copy(alpha = 0.3f),
            fontSize = 10.sp,
            letterSpacing = 0.1.em,
            modifier = (if (bordered) Modifier.border(1.dp, colors.edge, shape) else Modifier).padding(horizontal = 10.dp, vertical = 4.dp),
        )
    }
}

@Composable
private fun SectionHeader(title: String, action: (@Composable () -> Unit)? = null) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(title.uppercase(), color = Ember.colors.textDim, fontSize = 10.sp, letterSpacing = 0.1.em, modifier = Modifier.weight(1f))
        action?.invoke()
    }
}

/** `RecoveryPhrase`: two presses to show, and it hides by itself after a minute (trap 23). */
@Composable
private fun RecoveryPhrase(vm: AccountViewModel, hasPhrase: Boolean) {
    val colors = Ember.colors
    if (!hasPhrase || vm.phraseMissing) {
        Text(t("Imported from a private key, so there is no recovery phrase. Keep the key string itself."), color = colors.textDim, fontSize = 10.sp)
        return
    }
    val reveal = vm.reveal.reveal
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionHeader(t("Recovery phrase")) {
            when (reveal) {
                Reveal.Hidden -> MiniButton(t("Reveal"), colors.accent, bordered = false, onClick = vm::askReveal)
                Reveal.Confirming -> MiniButton(t("Cancel"), colors.textMuted, bordered = false, onClick = vm::cancelReveal)
                Reveal.Shown -> MiniButton(t("Hide"), colors.accent, bordered = false, onClick = vm::hidePhrase)
            }
        }
        when (reveal) {
            Reveal.Hidden -> Text(t("Twelve words that restore this identity on any device."), color = colors.textDim, fontSize = 10.sp)
            Reveal.Confirming -> {
                Text(
                    t("Anyone who sees these words owns this identity, and any wallet that shares the phrase. Make sure nobody is looking or recording."),
                    color = colors.warn,
                    fontSize = 10.sp,
                )
                val shape = RoundedCornerShape(6.dp)
                Box(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(min = TouchTarget)
                        .clickable(role = Role.Button, onClick = vm::showPhrase),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        t("Show the phrase").uppercase(),
                        color = colors.warn,
                        fontSize = 10.sp,
                        letterSpacing = 0.1.em,
                        modifier = Modifier.fillMaxWidth().border(1.dp, colors.warn, shape).padding(vertical = 6.dp),
                        textAlign = TextAlign.Center,
                    )
                }
            }
            Reveal.Shown -> {
                val shape = RoundedCornerShape(12.dp)
                SelectionContainer {
                    Text(
                        vm.phrase.orEmpty(),
                        color = colors.text,
                        fontFamily = MonoFamily,
                        fontSize = 14.sp,
                        lineHeight = 22.sp,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(shape)
                            .background(colors.bg2)
                            .border(1.dp, colors.edge, shape)
                            .padding(12.dp),
                    )
                }
                Text(t("Hides by itself after a minute."), color = colors.textDim, fontSize = 10.sp)
            }
        }
    }
}

/** `GoogleBackup`: unchecked is the one-press path; the box is for whoever wants a password too. */
@Composable
private fun GoogleBackup(vm: AccountViewModel, hasPhrase: Boolean) {
    val colors = Ember.colors
    val phase = vm.backup
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionHeader(t("Google Drive backup")) {
            if (phase == Backup.Idle || phase == Backup.Done) MiniButton(t("Back up"), colors.accent, bordered = false, onClick = vm::openBackupForm)
        }
        when (phase) {
            Backup.Idle -> Text(
                t("Keep a copy in your Google Drive, in a folder only Discordia can see. Sign in with Google on another device to get it back."),
                color = colors.textDim,
                fontSize = 10.sp,
            )
            Backup.Form -> BackupFormCard(vm, hasPhrase)
            Backup.Working -> Row(verticalAlignment = Alignment.CenterVertically) {
                Text(t("Finish signing in with Google…"), color = colors.textMuted, fontSize = 10.sp, modifier = Modifier.weight(1f))
                MiniButton(t("Cancel"), colors.textMuted, onClick = vm::cancelBackup)
            }
            Backup.Done -> Text(t("Backed up to Google Drive."), color = colors.up, fontSize = 10.sp)
            is Backup.Failed -> Row(verticalAlignment = Alignment.CenterVertically) {
                Text(LocalI18n.current.message(phase.message), color = colors.danger, fontSize = 10.sp, modifier = Modifier.weight(1f))
                MiniButton(t("Try again"), colors.accent, onClick = vm::openBackupForm)
            }
        }
    }
}

@Composable
private fun BackupFormCard(vm: AccountViewModel, hasPhrase: Boolean) {
    val colors = Ember.colors
    val form = vm.backupForm
    val shape = RoundedCornerShape(12.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.bg2)
            .border(1.dp, colors.edge, shape)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = TouchTarget)
                .clickable(role = Role.Checkbox) { vm.editBackup(form.copy(protect = !form.protect)) }
                .semantics(mergeDescendants = true) { toggleableState = ToggleableState(form.protect) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Checkbox(
                checked = form.protect,
                onCheckedChange = null,
                colors = CheckboxDefaults.colors(checkedColor = colors.accent, uncheckedColor = colors.border),
            )
            Text(t("Add extra password protection"), color = colors.text, fontSize = 11.sp)
        }
        if (form.protect) {
            PasswordField(form.password, t("Backup password")) { vm.editBackup(form.copy(password = it)) }
            PasswordField(form.confirm, t("Repeat the password")) { vm.editBackup(form.copy(confirm = it)) }
            if (form.tooShort) Text(t("At least {0} characters.", MIN_BACKUP_PASSWORD_CHARS.toString()), color = colors.danger, fontSize = 10.sp)
            if (form.mismatch) Text(t("The passwords don't match."), color = colors.danger, fontSize = 10.sp)
            Text(
                if (hasPhrase) {
                    t("You'll need this password to restore from Google. If you forget it, your recovery phrase still works.")
                } else {
                    t("You'll need this password to restore from Google. If you forget it, this backup can't be opened.")
                },
                color = colors.textDim,
                fontSize = 10.sp,
            )
        } else {
            Text(t("Without it, anyone who gets into this Google account can sign in as you."), color = colors.warn, fontSize = 10.sp)
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            MiniButton(t("Cancel"), colors.textMuted, onClick = vm::cancelBackup)
            MiniButton(t("Back up"), colors.accent, enabled = form.ready, onClick = vm::backUp)
        }
    }
}

/** A password box: never saved, so a recreation empties it. */
@Composable
fun PasswordField(value: String, placeholder: String, onDone: (() -> Unit)? = null, onChange: (String) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    BasicTextField(
        value = value,
        onValueChange = onChange,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .border(1.dp, colors.edge, shape),
        textStyle = TextStyle(color = colors.text, fontSize = 14.sp),
        cursorBrush = SolidColor(colors.accent),
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = if (onDone != null) ImeAction.Done else ImeAction.Next),
        keyboardActions = KeyboardActions(onDone = { onDone?.invoke() }),
        decorationBox = { field ->
            Box(Modifier.padding(12.dp)) {
                if (value.isEmpty()) Text(placeholder, color = colors.textDim, fontSize = 14.sp)
                field()
            }
        },
    )
}

/** A `<select>`: the current choice, and the list it opens. */
@Composable
private fun Choice(current: String, options: List<Pair<String?, String>>, description: String, onPick: (String?) -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    var open by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(6.dp)
    Box(modifier) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = TouchTarget)
                .clickable(role = Role.DropdownList) { open = true }
                .semantics { contentDescription = "$description: $current" },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                current,
                color = colors.text,
                fontFamily = MonoFamily,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .clip(shape)
                    .background(colors.panel2)
                    .border(1.dp, colors.border, shape)
                    .padding(horizontal = 8.dp, vertical = 6.dp),
            )
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.background(colors.panelSolid)) {
            for ((value, label) in options) {
                DropdownMenuItem(
                    text = { Text(label, color = colors.text, fontFamily = MonoFamily, fontSize = 12.sp) },
                    onClick = {
                        open = false
                        onPick(value)
                    },
                )
            }
        }
    }
}

private fun blobHost(url: String) = url.removePrefix("https://")

/** `BlobServerField`: where saved emoji pictures go so a DM can link them. */
@Composable
internal fun BlobServerField(servers: BlobServers, onPick: (String?) -> Unit, onAdd: suspend (String) -> Result<Unit>, onRemove: (String) -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var adding by rememberSaveable { mutableStateOf(false) }
    var draft by rememberSaveable { mutableStateOf("") }
    var note by rememberSaveable { mutableStateOf<String?>(null) }
    val current = servers.emoji
    val summary = current?.let { t("Emoji in DMs — {0}", blobHost(it)) } ?: t("Emoji in DMs — off")
    val off = t("Off — inside the message")
    val scope = rememberCoroutineScope()
    val add = {
        scope.launch {
            onAdd(draft).onSuccess {
                draft = ""
                adding = false
                note = null
            }.onFailure { note = it.message }
        }
        Unit
    }
    Disclosure(summary = { Text(summary, color = colors.textDim, fontSize = 10.sp) }) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
                t("Your saved emoji's pictures upload here so a DM can link them. Off: only small pictures fit inside the message; large ones go as text."),
                color = colors.textMuted,
                fontSize = 10.sp,
            )
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Choice(
                    current?.let(::blobHost) ?: off,
                    servers.choices.map<String, Pair<String?, String>> { it to blobHost(it) } + (null to off),
                    description = summary,
                    onPick = {
                        onPick(it)
                        note = null
                    },
                    modifier = Modifier.weight(1f),
                )
                current?.takeIf { it in servers.added }?.let { url ->
                    MiniButton(t("Remove"), colors.textDim, description = t("Remove this server from the list")) { onRemove(url) }
                }
                MiniButton(if (adding) t("Cancel") else t("+ Add"), colors.accent) {
                    adding = !adding
                    note = null
                }
            }
            if (adding) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    DxTextField(
                        draft,
                        { draft = it },
                        modifier = Modifier.weight(1f),
                        placeholder = t("https://blossom.example"),
                        fontFamily = MonoFamily,
                        fontSize = 11f,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { add() }),
                    )
                    MiniButton(t("Save"), colors.accent, onClick = add)
                }
            }
            note?.let { Text(i18n.message(it), color = colors.textMuted, fontSize = 10.sp) }
        }
    }
}

/** `FileServerField`: the Blossom server encrypted DM pictures upload to. */
@Composable
internal fun FileServerField(servers: BlobServers, onPick: (String?) -> Unit, onAdd: suspend (String) -> Result<Unit>) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var custom by rememberSaveable { mutableStateOf("") }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val off = t("Off")
    Disclosure(summary = { Text(t("Encrypted DM images — file server"), color = colors.textDim, fontSize = 10.sp) }) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
                t("Images are encrypted before uploading. Maximum 10 MiB per image. The server must accept encrypted binary files."),
                color = colors.textDim,
                fontSize = 10.sp,
            )
            Choice(
                servers.dmFiles ?: off,
                listOf<Pair<String?, String>>(null to off) + servers.choices.map { it to it },
                description = t("File server"),
                onPick = onPick,
            )
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                DxTextField(
                    custom,
                    { custom = it },
                    modifier = Modifier.weight(1f),
                    placeholder = t("https://blossom.example"),
                    fontSize = 11f,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                )
                MiniButton(t("Add"), colors.accent, bordered = false) {
                    scope.launch {
                        onAdd(custom)
                            .onSuccess {
                                custom = ""
                                error = null
                            }
                            .onFailure { error = it.message }
                    }
                }
            }
            error?.let { key(it) { Text(i18n.message(it), color = colors.danger, fontSize = 10.sp) } }
        }
    }
}
