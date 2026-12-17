package com.discordia.app.ui.identity

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.text.style.TextOverflow
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.FoundIdentity
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.IconAction
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.RowChevron

/** The first screen: with no key on the phone, one way forward and the ways back in under it. */
@Composable
internal fun ChooseStep(vm: IdentitySetupViewModel, error: String?, language: Language, onLanguage: (Language) -> Unit) {
    val found by vm.identities.collectAsStateWithLifecycle()
    ChooseFrame(language, onLanguage) {
        if (found.isEmpty()) NoKeyYet(vm, error) else Returning(vm, found, error)
    }
}

@Composable
private fun NoKeyYet(vm: IdentitySetupViewModel, error: String?) {
    Headline(
        t("Your account is a key, and only you hold it."),
        t("No email, no password. The same key signs you in on every server you join."),
        brand = true,
    )
    error?.let { ErrorBox(LocalI18n.current.message(it)) }
    ComingFromDiscordia(vm)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PrimaryButton(t("Create a new key"), onClick = vm::create, icon = DxIcons.Key)
        Text(
            t("You'll get 12 words to write down. They are the only way back in."),
            color = Ember.colors.textDim,
            fontSize = 12.sp,
            lineHeight = 17.sp,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        LabelledRule(t("Already have one?"))
        GroupedList(dividerInset = 50.dp) {
            GroupedRow(
                t("Import a private key"),
                icon = DxIcons.Key,
                subtitle = t("A key you copied from another Nostr app"),
                minHeight = 60.dp,
                onClick = { vm.choose(SetupStep.ImportKey) },
            ) { RowChevron() }
        }
    }
}

/** A new package cannot read the old one's files, so a tester's key comes back by phrase or Drive. */
@Composable
private fun ComingFromDiscordia(vm: IdentitySetupViewModel) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(20.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.edgeStrong, shape)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                t("Coming from Discordia?"), // LEGACY: names the old app on purpose
                color = colors.text,
                fontFamily = DisplayFamily,
                fontWeight = FontWeight.SemiBold,
                fontSize = 17.sp,
                modifier = Modifier.semantics { heading() },
            )
            Text(
                t("Your key moves with you. Bring it back with your 12 words or a Drive backup."),
                color = colors.textMuted,
                fontSize = 13.sp,
                lineHeight = 19.sp,
            )
        }
        GroupedList(dividerInset = 50.dp) {
            GroupedRow(
                t("Restore from 12 words"),
                icon = DxIcons.ChannelList,
                subtitle = t("Works with the words from any Nostr wallet"),
                minHeight = 60.dp,
                onClick = { vm.choose(SetupStep.RestorePhrase) },
            ) { RowChevron() }
            if (vm.googleAvailable) {
                GroupedRow(
                    t("Sign in with Google"),
                    icon = DxIcons.Cloud,
                    subtitle = t("Bring back a Drive backup"),
                    minHeight = 60.dp,
                    onClick = vm::startGoogle,
                ) { RowChevron() }
            }
        }
    }
}

/** A key is already here: signing in with it leads, and every other way in sits under it. */
@Composable
private fun Returning(vm: IdentitySetupViewModel, found: List<FoundIdentity>, error: String?) {
    Headline(
        t("Welcome back"),
        if (found.size == 1) t("This key is already on this phone.") else t("These keys are already on this phone."),
    )
    error?.let { ErrorBox(LocalI18n.current.message(it)) }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        for (identity in found) {
            key(identity.pubkey) { FoundKeyCard(identity, vm) }
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        LabelledRule(t("Other ways in"))
        val ways = buildList {
            add(Way(DxIcons.Plus, t("New key"), true, vm::create))
            if (vm.googleAvailable) add(Way(DxIcons.Cloud, t("Google"), false, vm::startGoogle))
            add(Way(DxIcons.ChannelList, t("12 words"), false) { vm.choose(SetupStep.RestorePhrase) })
            add(Way(DxIcons.Key, t("Private key"), false) { vm.choose(SetupStep.ImportKey) })
        }
        for (pair in ways.chunked(2)) {
            Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (way in pair) WayTile(way, Modifier.weight(1f).fillMaxHeight())
                if (pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

private class Way(val icon: ImageVector, val label: String, val lead: Boolean, val onClick: () -> Unit)

@Composable
private fun WayTile(way: Way, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier
            .heightIn(min = 52.dp)
            .clip(shape)
            .border(1.dp, colors.border, shape)
            .clickable(role = Role.Button, onClick = way.onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(way.icon, contentDescription = null, tint = if (way.lead) colors.accent else colors.textMuted, modifier = Modifier.size(20.dp))
        Text(way.label, color = colors.text, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun FoundKeyCard(identity: FoundIdentity, vm: IdentitySetupViewModel) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(20.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.edgeStrong, shape)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Avatar(null, identity.displayName, size = 52.dp, fontSize = 20f, corner = 14.dp)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        identity.displayName,
                        color = colors.text,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Text("#" + Fingerprint.discriminator(identity.pubkey), color = colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp, maxLines = 1)
                }
                Text(
                    Fingerprint.shortNpub(identity.npub, head = 12, tail = 4),
                    color = colors.textDim,
                    fontFamily = MonoFamily,
                    fontSize = 11.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            KeyMenu(identity, vm, Modifier.offset(x = 10.dp, y = (-10).dp))
        }
        SignatureBars(identity.pubkey, count = 12, height = 5.dp)
        PrimaryButton(t("Continue as {0}", identity.displayName), onClick = { vm.signIn(identity.pubkey) })
    }
}

/** Forgetting cannot be undone, so it is off the card and still asks twice. */
@Composable
private fun KeyMenu(identity: FoundIdentity, vm: IdentitySetupViewModel, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    var open by remember { mutableStateOf(false) }
    val asking = vm.confirmingForget == identity.pubkey
    fun close() {
        open = false
        if (vm.confirmingForget == identity.pubkey) vm.confirmingForget = null
    }
    Box(modifier) {
        IconAction(DxIcons.MoreVertical, t("Options for {0}", identity.displayName), { open = true }, iconSize = 22.dp)
        DropdownMenu(expanded = open, onDismissRequest = ::close, modifier = Modifier.background(colors.panelSolid)) {
            DropdownMenuItem(
                leadingIcon = { Icon(DxIcons.Trash, contentDescription = null, tint = colors.danger, modifier = Modifier.size(20.dp)) },
                text = {
                    Column(Modifier.padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            if (asking) t("Tap again to forget") else t("Forget this key"),
                            color = colors.danger,
                            fontSize = 14.5.sp,
                            fontWeight = if (asking) FontWeight.SemiBold else FontWeight.Normal,
                            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        )
                        Text(
                            t("Deletes this key from this phone. Without its recovery words it cannot be brought back."),
                            color = colors.textDim,
                            fontSize = 12.sp,
                            lineHeight = 16.sp,
                        )
                    }
                },
                onClick = {
                    vm.forget(identity.pubkey)
                    if (asking) open = false
                },
            )
        }
    }
}

/** The mark and the language chip, over a column that sits at the bottom of the screen and scrolls when it must. */
@Composable
private fun ChooseFrame(language: Language, onLanguage: (Language) -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 22.dp, top = 10.dp, end = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val mark = RoundedCornerShape(10.dp)
            Box(
                Modifier.size(36.dp).clip(mark).background(colors.accentSoft).border(1.dp, colors.borderStrong, mark).clearAndSetSemantics {},
                contentAlignment = Alignment.Center,
            ) {
                Text(t("Discordia").take(1), color = colors.accent, fontFamily = DisplayFamily, fontWeight = FontWeight.ExtraBold, fontSize = 17.sp)
            }
            Spacer(Modifier.weight(1f))
            LanguageChip(language, onLanguage)
        }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val full = maxHeight
            Column(
                Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .heightIn(min = full)
                    .padding(start = 20.dp, top = 20.dp, end = 20.dp, bottom = 12.dp),
                verticalArrangement = Arrangement.Bottom,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Column(
                    Modifier.widthIn(max = SetupWidth).fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(24.dp),
                    content = content,
                )
            }
        }
    }
}

@Composable
private fun Headline(title: String, blurb: String, brand: Boolean = false) {
    val colors = Ember.colors
    Column(Modifier.padding(horizontal = 2.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (brand) {
            Text(
                t("Discordia").uppercase(),
                color = colors.accent,
                fontFamily = MonoFamily,
                fontWeight = FontWeight.SemiBold,
                fontSize = 11.sp,
                letterSpacing = 0.1.em,
            )
        }
        Text(
            title,
            color = colors.text,
            fontFamily = DisplayFamily,
            fontWeight = FontWeight.ExtraBold,
            fontSize = 34.sp,
            lineHeight = 36.sp,
            letterSpacing = (-0.02).em,
            modifier = Modifier.semantics { heading() },
        )
        Text(blurb, color = colors.textMuted, fontSize = 15.sp, lineHeight = 22.sp)
    }
}
