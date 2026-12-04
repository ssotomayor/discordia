package com.discordia.app.ui.you

import kotlinx.coroutines.delay
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.BuildConfig
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.Identity
import com.discordia.app.model.truncateUsername
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.theme.themeOf
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.agents.AgentsViewModel
import com.discordia.app.ui.appearance.AppearanceViewModel
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.RowChevron
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.home.AccountViewModel
import com.discordia.app.ui.profile.ProfileViewModel
import com.discordia.app.ui.social.RelaySheet
import com.discordia.app.ui.social.relayColor
import com.discordia.app.ui.social.relaySummary

/**
 * The You tab. [connected] decides what the core offers: the profile editor needs a session, and
 * the recovery phrase is never shown inside one (trap 23).
 */
@Composable
fun YouScreen(vm: AppViewModel, identity: Identity, connected: Boolean, onOpenSettings: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val core = vm.core
    val account: AccountViewModel = viewModel(factory = AppViewModel.Factory)
    val appearanceVm: AppearanceViewModel = viewModel(factory = AppViewModel.Factory)
    val agents: AgentsViewModel = viewModel(factory = AppViewModel.Factory)
    val profile: ProfileViewModel = viewModel(factory = AppViewModel.Factory)
    val relays by vm.relays.collectAsStateWithLifecycle()
    val appearance by core.appearance.collectAsStateWithLifecycle()
    var fileServers by rememberSaveable { mutableStateOf(false) }
    var relayDetail by rememberSaveable { mutableStateOf(false) }
    var keyFile by remember(identity.pubkey) { mutableStateOf<String?>(null) }
    var keyFileShown by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(identity.pubkey) { keyFile = core.identityFilePath() }
    LaunchedEffect(identity.pubkey) { account.attach(identity.pubkey) }
    DisposableEffect(account) { onDispose { account.leave() } }
    var signOutAsked by remember { mutableStateOf(false) }
    val again = t("Tap again to sign out")
    LaunchedEffect(signOutAsked) {
        if (signOutAsked) {
            delay(4_000)
            signOutAsked = false
        }
    }
    BackEntry(BackPriority.CONTENT, enabled = fileServers) { fileServers = false }

    Box(modifier.fillMaxSize()) {
        Column(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .imePadding()
                .verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.widthIn(max = 706.dp).fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 20.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                AccountHeader(identity, connected, onRename = core::rename, onEditProfile = profile::open)
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    SectionLabel(t("Your key"), Modifier.padding(horizontal = 4.dp))
                    GroupedList(dividerInset = 46.dp) {
                        RecoveryPhrase(account, identity.hasPhrase, connected)
                        if (core.googleDriveAvailable) GoogleBackup(account, identity.hasPhrase)
                        GroupedRow(
                            t("File servers"),
                            icon = DxIcons.Image,
                            subtitle = t("Saved emoji · emoji in DMs · encrypted DM images"),
                            onClick = { fileServers = true },
                        ) { RowChevron() }
                        keyFile?.let { path ->
                            Column {
                                GroupedRow(t("Identity file location"), icon = DxIcons.Folder, onClick = { keyFileShown = !keyFileShown }) {
                                    Icon(
                                        if (keyFileShown) DxIcons.ChevronDown else DxIcons.ChevronRight,
                                        contentDescription = null,
                                        tint = colors.textDim,
                                        modifier = Modifier.size(20.dp),
                                    )
                                }
                                if (keyFileShown) {
                                    SelectionContainer {
                                        Text(
                                            path,
                                            color = colors.textMuted,
                                            fontFamily = MonoFamily,
                                            fontSize = 11.5.sp,
                                            lineHeight = 17.sp,
                                            modifier = Modifier.padding(start = 46.dp, end = 14.dp, bottom = 12.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    SectionLabel(t("App"), Modifier.padding(horizontal = 4.dp))
                    GroupedList(dividerInset = 46.dp) {
                        GroupedRow(t("Settings"), icon = DxIcons.Gear, onClick = onOpenSettings) { RowChevron() }
                        GroupedRow(t("Appearance"), icon = DxIcons.Palette, onClick = { appearanceVm.show(true) }) {
                            val theme = themeOf(appearance.theme)
                            Box(Modifier.size(12.dp).clip(CircleShape).background(colors.accent))
                            Text(LocalI18n.current.label(theme.label), color = colors.textDim, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        GroupedRow(t("Agents"), icon = DxIcons.Bot, onClick = agents::show) { RowChevron() }
                        GroupedRow(
                            t("Nostr relays"),
                            icon = DxIcons.Relay,
                            onClick = { relayDetail = true },
                        ) {
                            val summary = relaySummary(relays)
                            Row(
                                Modifier.clearAndSetSemantics { contentDescription = summary },
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Box(Modifier.size(8.dp).clip(CircleShape).background(relayColor(relays)))
                                Text("${relays.up}/${relays.total}", color = colors.textMuted, fontFamily = MonoFamily, fontSize = 12.sp)
                            }
                        }
                    }
                }
                Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    // Inside a session a slip would drop the call too, so there it asks twice.
                    val meaning = t("Sign out. The key stays on this machine — the setup screen lists it again.")
                    Row(
                        Modifier
                            .heightIn(min = TouchTarget)
                            .clip(RoundedCornerShape(12.dp))
                            .clickable(role = Role.Button) {
                                if (connected && !signOutAsked) signOutAsked = true else core.signOut()
                            }
                            .semantics(mergeDescendants = true) { contentDescription = if (signOutAsked) again else meaning }
                            .padding(end = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(DxIcons.LogOut, contentDescription = null, tint = colors.danger, modifier = Modifier.size(20.dp))
                        Text(
                            if (signOutAsked) again else t("Sign out"),
                            color = colors.danger,
                            fontSize = 14.sp,
                            fontWeight = if (signOutAsked) FontWeight.SemiBold else FontWeight.Medium,
                            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        )
                    }
                    Box(Modifier.weight(1f))
                    Text(BuildConfig.VERSION_NAME, color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp)
                }
            }
        }
        if (fileServers) FileServersPage(core, onBack = { fileServers = false })
        if (relayDetail) RelaySheet(relays) { relayDetail = false }
    }
}

/** Who this is; the edit button opens the profile editor inside a session, and renames in place without one. */
@Composable
private fun AccountHeader(identity: Identity, connected: Boolean, onRename: (String) -> Unit, onEditProfile: () -> Unit) {
    val colors = Ember.colors
    var renaming by rememberSaveable { mutableStateOf(false) }
    var draft by rememberSaveable { mutableStateOf(identity.displayName) }
    val save = {
        val name = draft.trim()
        if (name.isNotEmpty()) onRename(name)
        renaming = false
    }
    Column(Modifier.padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Avatar(identity.avatar, identity.displayName, size = 60.dp, fontSize = 24f, corner = 16.dp)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (renaming) {
                    DxTextField(
                        draft,
                        { draft = truncateUsername(it) },
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { save() }),
                    )
                } else {
                    Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(
                            identity.displayName,
                            color = colors.text,
                            fontFamily = DisplayFamily,
                            letterSpacing = DisplayTracking,
                            fontWeight = FontWeight.Bold,
                            fontSize = 21.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false).semantics { heading() },
                        )
                        Text("#" + Fingerprint.discriminator(identity.pubkey), color = colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp, modifier = Modifier.padding(bottom = 3.dp))
                    }
                }
                SelectionContainer {
                    Text(identity.npub, color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            val shape = RoundedCornerShape(14.dp)
            when {
                renaming -> IconAction(DxIcons.Check, t("Save"), save, modifier = Modifier.border(1.dp, colors.accent, shape), tint = colors.accent, iconSize = 21.dp)
                connected -> IconAction(DxIcons.Edit, t("Edit profile"), onEditProfile, modifier = Modifier.border(1.dp, colors.border, shape), iconSize = 21.dp)
                else -> IconAction(
                    DxIcons.Edit,
                    t("Rename — your pubkey stays the same"),
                    {
                        draft = identity.displayName
                        renaming = true
                    },
                    modifier = Modifier.border(1.dp, colors.border, shape),
                    iconSize = 21.dp,
                )
            }
        }
        val signature = remember(identity.pubkey) { Fingerprint.colorSignature(identity.pubkey, 16).map { it.toColor() } }
        Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            for (c in signature) Box(Modifier.weight(1f).height(6.dp).clip(RoundedCornerShape(3.dp)).background(c))
        }
        Text(
            t("This color signature is derived from your public key. Nobody else has it."),
            color = colors.textDim,
            fontSize = 11.5.sp,
            lineHeight = 16.sp,
        )
        if (!connected) {
            Text(
                t("Connect to a server to edit your picture, status and About."),
                color = colors.textDim,
                fontSize = 11.5.sp,
                lineHeight = 16.sp,
            )
        }
    }
}
