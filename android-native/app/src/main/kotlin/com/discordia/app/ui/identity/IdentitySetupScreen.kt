package com.discordia.app.ui.identity

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.BackupSummary
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.FoundIdentity
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FieldLabel
import com.discordia.app.ui.components.LanguageSelector
import com.discordia.app.ui.components.TextAction
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.home.PasswordField

@Composable
fun IdentitySetupScreen(vm: IdentitySetupViewModel, language: Language, onLanguage: (Language) -> Unit) {
    val colors = Ember.colors
    val step by vm.step.collectAsStateWithLifecycle()
    val error by vm.error.collectAsStateWithLifecycle()
    Column(
        Modifier
            .fillMaxSize()
            .background(colors.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        Spacer(Modifier.height(32.dp))
        LanguageSelector(language, onLanguage, Modifier.padding(horizontal = 32.dp, vertical = 8.dp))
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .heightIn(min = maxHeight)
                    .padding(horizontal = 32.dp, vertical = 32.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Column(Modifier.widthIn(max = 448.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(
                            t("Set up your identity"),
                            color = colors.text,
                            fontFamily = DisplayFamily,
                            letterSpacing = DisplayTracking,
                            fontWeight = FontWeight.Bold,
                            fontSize = 24.sp,
                        )
                        Text(
                            t("Your identity is universal — the same account on every server you join."),
                            color = colors.textMuted,
                            fontSize = 14.sp,
                        )
                    }
                    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
                    error?.let { ErrorBox(LocalI18n.current.message(it)) }
                    key(step) {
                        when (step) {
                            SetupStep.Choose -> ChooseStep(vm)
                            SetupStep.Create -> CreateStep(vm)
                            SetupStep.RestorePhrase -> RestoreStep(vm)
                            SetupStep.ImportKey -> ImportStep(vm)
                            SetupStep.Google -> GoogleStep(vm)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ErrorBox(message: String) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Text(
        message,
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, colors.danger.copy(alpha = 0.4f), shape)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        color = colors.danger,
        fontSize = 12.sp,
    )
}

@Composable
private fun ChooseStep(vm: IdentitySetupViewModel) {
    val found by vm.identities.collectAsStateWithLifecycle()
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (found.isNotEmpty()) DetectedIdentities(found, vm)
        if (vm.googleAvailable) {
            ChooseOption(
                t("Sign in with Google"),
                t("Bring back an identity you backed up to your Google Drive."),
                onClick = vm::startGoogle,
            )
        }
        ChooseOption(
            t("Create new identity"),
            t("Generate a fresh Nostr keypair. You'll get a 12-word recovery phrase to save."),
            onClick = vm::create,
        )
        ChooseOption(
            t("Restore from seed phrase"),
            t("Paste a 12-word BIP39 phrase. Works with any NIP-06 Nostr wallet."),
            onClick = { vm.choose(SetupStep.RestorePhrase) },
        )
        ChooseOption(
            t("Import private key"),
            t("Paste an nsec (bech32) or a 64-char hex secret key."),
            onClick = { vm.choose(SetupStep.ImportKey) },
        )
    }
}

/** `GoogleSignIn`: the setup screen's way back in from a Drive backup. */
@Composable
private fun GoogleStep(vm: IdentitySetupViewModel) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        when (val phase = vm.google) {
            GooglePhase.Working -> Text(t("Finish signing in with Google…"), color = colors.textMuted, fontSize = 14.sp)
            GooglePhase.Opening -> Text(t("Opening your identity…"), color = colors.textMuted, fontSize = 14.sp)
            GooglePhase.Empty -> {
                Text(t("No Discordia identities are backed up in that Google account."), color = colors.textMuted, fontSize = 14.sp)
                PrimaryButton(t("Try again"), enabled = true, onClick = vm::fetchBackups)
            }
            is GooglePhase.Choosing -> {
                Text(t("Choose the identity to sign in with."), color = colors.textMuted, fontSize = 14.sp)
                for (backup in phase.found) {
                    key(backup.pubkey) { BackupRow(backup) { vm.chooseBackup(backup) } }
                }
            }
            is GooglePhase.Unlock -> {
                Text(t("{0} is protected with a backup password.", phase.backup.displayName), color = colors.textMuted, fontSize = 14.sp)
                PasswordField(vm.backupPassword, t("Backup password"), onDone = { vm.unlockBackup(phase.backup) }) { vm.backupPassword = it }
                vm.unlockError?.let { Text(i18n.message(it), color = colors.danger, fontSize = 12.sp) }
                PrimaryButton(t("Unlock"), enabled = vm.backupPassword.isNotEmpty(), onClick = { vm.unlockBackup(phase.backup) })
            }
            is GooglePhase.Failed -> {
                ErrorBox(i18n.message(phase.message))
                PrimaryButton(t("Try again"), enabled = true, onClick = vm::fetchBackups)
            }
        }
        TextAction(t("← back"), onClick = vm::cancelGoogle)
    }
}

@Composable
private fun BackupRow(backup: BackupSummary, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(shape)
            .border(1.dp, colors.edge, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Avatar(null, backup.displayName, size = 32.dp, fontSize = 14f)
        Text(
            buildAnnotatedString {
                append(backup.displayName)
                withStyle(SpanStyle(color = colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp)) {
                    append(" #" + Fingerprint.discriminator(backup.pubkey))
                }
            },
            color = colors.text,
            fontSize = 14.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(start = 12.dp),
        )
        if (backup.protected) {
            Text(t("password").uppercase(), color = colors.textDim, fontSize = 10.sp, letterSpacing = 0.1.em)
        }
    }
}

@Composable
private fun ChooseOption(title: String, blurb: String, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.edge, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(16.dp),
    ) {
        Text(title, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium)
        Text(blurb, color = colors.textMuted, fontSize = 12.sp, lineHeight = 18.sp, modifier = Modifier.padding(top = 4.dp))
    }
}

@Composable
private fun DetectedIdentities(found: List<FoundIdentity>, vm: IdentitySetupViewModel) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.Bottom) {
            FieldLabel(t("On this machine"), Modifier.weight(1f))
            if (found.size > 1) {
                Text(i18n.plural("{0} key", "{0} keys", found.size), color = colors.textDim, fontSize = 10.sp)
            }
        }
        for (identity in found) {
            key(identity.pubkey) { FoundRow(identity, vm) }
        }
        Row(Modifier.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f).height(1.dp).background(colors.edge))
            Text(
                t("or").uppercase(),
                color = colors.textDim,
                fontSize = 10.sp,
                modifier = Modifier.padding(horizontal = 12.dp),
            )
            Box(Modifier.weight(1f).height(1.dp).background(colors.edge))
        }
    }
}

@Composable
private fun FoundRow(identity: FoundIdentity, vm: IdentitySetupViewModel) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val asking = vm.confirmingForget == identity.pubkey
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.edge, shape)
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier
                .weight(1f)
                .clickable(role = Role.Button) { vm.signIn(identity.pubkey) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val initialShape = RoundedCornerShape(8.dp)
            Box(
                Modifier
                    .size(36.dp)
                    .clip(initialShape)
                    .background(colors.bg2)
                    .border(1.dp, colors.edge, initialShape),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    identity.displayName.firstOrNull()?.let { if (it in 'a'..'z') it - 32 else it }?.toString() ?: "?",
                    color = colors.accent,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
            Column(Modifier.weight(1f).padding(start = 12.dp)) {
                Row(verticalAlignment = Alignment.Bottom) {
                    Text(
                        identity.displayName,
                        color = colors.text,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Text(
                        "#" + Fingerprint.discriminator(identity.pubkey),
                        color = colors.textDim,
                        fontFamily = MonoFamily,
                        fontSize = 10.sp,
                        modifier = Modifier.padding(start = 6.dp),
                    )
                }
                Text(
                    Fingerprint.shortNpub(identity.npub, head = 12, tail = 4),
                    color = colors.textDim,
                    fontFamily = MonoFamily,
                    fontSize = 10.sp,
                    maxLines = 1,
                )
                SignatureBars(identity.pubkey, count = 12, height = 4, gap = 2, modifier = Modifier.padding(top = 6.dp))
            }
        }
        val forgetShape = RoundedCornerShape(6.dp)
        Box(
            Modifier
                .padding(start = 8.dp)
                .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                .clickable(role = Role.Button, onClickLabel = t("Delete this key from this machine. Without its recovery phrase it cannot be brought back.")) {
                    vm.forget(identity.pubkey)
                },
            contentAlignment = Alignment.Center,
        ) {
            if (asking) {
                Text(
                    t("Forget?").uppercase(),
                    color = colors.danger,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .border(1.dp, colors.danger, forgetShape)
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                )
            } else {
                Text("✕", color = colors.textDim, fontSize = 11.sp)
            }
        }
    }
}

@Composable
private fun SignatureBars(pubkey: String, count: Int, height: Int, gap: Int, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap.dp)) {
        for (hsl in Fingerprint.colorSignature(pubkey, count)) {
            Box(
                Modifier
                    .weight(1f)
                    .height(height.dp)
                    .clip(RoundedCornerShape(50))
                    .background(hsl.toColor()),
            )
        }
    }
}

@Composable
private fun CreateStep(vm: IdentitySetupViewModel) {
    val colors = Ember.colors
    val draft by vm.draft.collectAsStateWithLifecycle()
    val busy by vm.busy.collectAsStateWithLifecycle()
    val identity = draft ?: return
    val box = RoundedCornerShape(12.dp)
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            FieldLabel(t("Your pubkey"))
            SelectionContainer {
                Text(
                    identity.pubkey,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(box)
                        .background(colors.bg2)
                        .border(1.dp, colors.edge, box)
                        .padding(12.dp),
                    color = colors.textMuted,
                    fontFamily = MonoFamily,
                    fontSize = 12.sp,
                    lineHeight = 19.sp,
                )
            }
            SignatureBars(identity.pubkey, count = 16, height = 8, gap = 4, modifier = Modifier.padding(top = 4.dp))
        }
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                FieldLabel(t("Recovery phrase"), Modifier.weight(1f))
                Box(
                    Modifier
                        .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                        .clickable(role = Role.Button) { vm.reveal = !vm.reveal },
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Text(
                        (if (vm.reveal) t("Hide") else t("Reveal")).uppercase(),
                        color = colors.accent,
                        fontSize = 10.sp,
                    )
                }
            }
            Text(
                if (vm.reveal) identity.phrase else dotMask(identity.phrase),
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(box)
                    .background(colors.bg2)
                    .border(1.dp, colors.edge, box)
                    .padding(12.dp),
                color = colors.text,
                fontFamily = MonoFamily,
                fontSize = 14.sp,
                lineHeight = 22.sp,
            )
            Text(
                t("Write this down. It's the only way to restore your identity if you lose this device."),
                color = colors.warn,
                fontSize = 10.sp,
            )
        }
        DisplayNameField(vm, placeholder = null)
        PrimaryButton(
            t("I've saved my phrase — continue"),
            enabled = !busy && vm.displayName.isNotBlank(),
            onClick = vm::confirm,
        )
        TextAction(t("← back"), onClick = vm::back)
    }
}

@Composable
private fun RestoreStep(vm: IdentitySetupViewModel) {
    val busy by vm.busy.collectAsStateWithLifecycle()
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            FieldLabel(t("12-word recovery phrase"))
            DxTextField(
                vm.phrase,
                { vm.phrase = it },
                placeholder = t("apple banana cherry dog ..."),
                singleLine = false,
                minLines = 4,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            )
        }
        DisplayNameField(vm, placeholder = t("your-handle"))
        PrimaryButton(
            t("Restore identity"),
            enabled = !busy && vm.displayName.isNotBlank() && vm.phrase.isNotBlank(),
            onClick = vm::restore,
        )
        TextAction(t("← back"), onClick = vm::back)
    }
}

@Composable
private fun ImportStep(vm: IdentitySetupViewModel) {
    val colors = Ember.colors
    val busy by vm.busy.collectAsStateWithLifecycle()
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            FieldLabel(t("Private key (nsec or hex)"))
            DxTextField(
                vm.privateKey,
                { vm.privateKey = it },
                placeholder = t("nsec1… or 64-char hex"),
                singleLine = false,
                minLines = 3,
                fontFamily = MonoFamily,
                fontSize = 11f,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            )
            Text(
                t("Accepts an nsec (bech32) or a raw 32-byte secret as 64 hex chars."),
                color = colors.textDim,
                fontSize = 10.sp,
            )
        }
        DisplayNameField(vm, placeholder = t("your-handle"))
        val warnShape = RoundedCornerShape(8.dp)
        Text(
            t("Keys imported this way have no seed phrase. Back up the key string itself if you want to restore later."),
            modifier = Modifier
                .fillMaxWidth()
                .border(1.dp, colors.edge, warnShape)
                .padding(10.dp),
            color = colors.warn,
            fontSize = 10.sp,
            lineHeight = 16.sp,
        )
        PrimaryButton(
            t("Import identity"),
            enabled = !busy && vm.displayName.isNotBlank() && vm.privateKey.isNotBlank(),
            onClick = vm::importKey,
        )
        TextAction(t("← back"), onClick = vm::back)
    }
}

@Composable
private fun DisplayNameField(vm: IdentitySetupViewModel, placeholder: String?) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        FieldLabel(t("Display name"))
        DxTextField(vm.displayName, vm::editName, placeholder = placeholder)
    }
}

private fun dotMask(text: String): String =
    text.map { if (it.isWhitespace()) it else '•' }.joinToString("")
