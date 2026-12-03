package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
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
import com.discordia.app.model.CatalogEntry
import com.discordia.app.model.GuildHub
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.Backdrop
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.TouchTarget
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

private enum class HubTab { Create, Explore, Discord }

/**
 * `AddGuildDialog`: create a guild, browse this host's public ones, join by code, or import from
 * Discord. It cannot be closed while a request waits or an import runs, and closes once the guild is in.
 */
@Composable
fun AddGuildSheet(core: Core, onClose: () -> Unit) {
    var opened by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        if (!opened) core.openGuildHub()
        opened = true
    }
    var tab by rememberSaveable { mutableStateOf(HubTab.Create) }
    var filter by rememberSaveable { mutableStateOf("") }
    var hiddenError by rememberSaveable { mutableStateOf<String?>(null) }
    val hub by remember(filter) { core.guildHub(filter) }.collectAsStateWithLifecycle()
    // Only a finish seen after an unfinished snapshot is this sheet's: the one before the reset is stale.
    var fresh by remember { mutableStateOf(false) }
    LaunchedEffect(hub.finished) {
        if (hub.finished == null) fresh = true else if (fresh) onClose()
    }
    val scope = rememberCoroutineScope()
    val discord by core.discordImport.collectAsStateWithLifecycle()
    var discordOpened by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(tab) {
        if (tab == HubTab.Discord && !discordOpened) {
            core.openDiscordImport()
            discordOpened = true
        }
    }
    val locked = hub.busy || discord.locked
    // Closing forgets the token, as the panel's unmount did; a running import refuses it.
    val close: () -> Unit = { if (!locked) scope.launch { if (core.closeDiscordImport()) onClose() } }
    BackEntry(BackPriority.OVERLAY, onBack = close)
    HubFrame(onDismiss = close) {
        Header(locked = locked, onClose = close)
        Tabs(tab, locked = locked) { next ->
            tab = next
            hiddenError = hub.error
            if (next == HubTab.Explore && !hub.catalogLoaded) scope.launch { core.browseGuilds(more = false) }
        }
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            hub.error?.takeIf { it != hiddenError }?.let { ErrorBox(it) }
            when (tab) {
                HubTab.Create -> CreatePanel(core, hub, locked, scope)
                HubTab.Explore -> ExplorePanel(core, hub, locked, filter, { filter = it }, scope)
                HubTab.Discord -> DiscordImportPanel(
                    discord,
                    DiscordActions(
                        onToken = core::setDiscordToken,
                        onFind = core::findDiscordServers,
                        onChoose = { id -> scope.launch { core.chooseDiscordServer(id) } },
                        onBack = core::discordImportBack,
                        onStart = core::startDiscordImport,
                        onOpenGuild = {
                            val made = discord.guildId
                            core.openImportedGuild()
                            made?.let { core.selectGuild(it) }
                            onClose()
                        },
                        onClose = close,
                    ),
                )
            }
        }
    }
}

/** `.guild-hub`: 520 dp at most, 14 dp corners, never taller than the screen. */
@Composable
private fun HubFrame(onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    Box(Modifier.fillMaxSize()) {
        Backdrop(dim = true, onDismiss = onDismiss)
        BoxWithConstraints(
            Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).padding(16.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                Modifier
                    .widthIn(max = 520.dp)
                    .fillMaxWidth()
                    .heightIn(max = maxHeight * 0.85f)
                    .shadow(24.dp, shape)
                    .clip(shape)
                    .background(colors.panelSolid)
                    .border(1.dp, colors.border, shape)
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {}),
                content = content,
            )
        }
    }
}

@Composable
private fun Header(locked: Boolean, onClose: () -> Unit) {
    val colors = Ember.colors
    val label = t("Close")
    Row(Modifier.fillMaxWidth().padding(start = 16.dp, top = 16.dp, end = 4.dp, bottom = 12.dp), verticalAlignment = Alignment.Top) {
        Column(Modifier.weight(1f)) {
            Text(t("Add guild"), color = colors.text, fontSize = 19.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
            Text(
                t("Create a home, join one here, or bring yours from Discord."),
                color = colors.textMuted,
                fontSize = 12.sp,
                lineHeight = 19.sp,
                modifier = Modifier.padding(top = 8.dp),
            )
        }
        Box(
            Modifier
                .size(TouchTarget)
                .alpha(if (locked) 0.45f else 1f)
                .clickable(enabled = !locked, role = Role.Button, onClickLabel = label, onClick = onClose),
            contentAlignment = Alignment.Center,
        ) {
            Text("×", color = colors.textMuted, fontSize = 22.sp)
        }
    }
}

@Composable
private fun Tabs(current: HubTab, locked: Boolean, onSelect: (HubTab) -> Unit) {
    val colors = Ember.colors
    Column {
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (choice in HubTab.entries) {
                val label = when (choice) {
                    HubTab.Create -> t("Create")
                    HubTab.Explore -> t("Explore")
                    HubTab.Discord -> LocalI18n.current.label("Discord")
                }
                HubButton(
                    label,
                    primary = choice == current,
                    enabled = !locked,
                    role = Role.Tab,
                    modifier = Modifier.weight(1f).semantics { selected = choice == current },
                ) { onSelect(choice) }
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
    }
}

@Composable
private fun ErrorBox(message: String) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(7.dp)
    Text(
        LocalI18n.current.message(message),
        color = colors.danger,
        fontSize = 12.sp,
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, colors.danger, shape)
            .padding(horizontal = 12.dp, vertical = 10.dp)
            .semantics { liveRegion = LiveRegionMode.Assertive },
    )
}

@Composable
private fun CreatePanel(core: Core, hub: GuildHub, locked: Boolean, scope: CoroutineScope) {
    var name by rememberSaveable { mutableStateOf("") }
    val canCreate = !locked && hub.ready && name.isNotBlank()
    val create: () -> Unit = { if (canCreate) scope.launch { core.createGuild(name) } }
    PanelHeading(t("Your own guild"))
    Description(t("Create a new space on this server. You can set its picture, channels and permissions afterwards."))
    if (!hub.mayCreate) {
        Description(t("Only this server's operator creates guilds here."))
        return
    }
    FieldLabel(t("Guild name"))
    DxTextField(
        value = name,
        onValueChange = { if (it.length <= hub.nameMaxChars) name = it },
        placeholder = t("Give your guild a name"),
        fontSize = 13f,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { create() }),
    )
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
        HubButton(if (hub.busy) t("Creating…") else t("Create guild"), primary = true, enabled = canCreate) { create() }
    }
}

@Composable
private fun ExplorePanel(core: Core, hub: GuildHub, locked: Boolean, filter: String, onFilter: (String) -> Unit, scope: CoroutineScope) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val idle = !locked && !hub.catalogLoading && hub.ready
    PanelHeading(t("Find your next guild"))
    Description(t("Browse public guilds on this host, or join with an invite code."))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        DxTextField(value = filter, onValueChange = onFilter, placeholder = t("Search guilds…"), fontSize = 13f, modifier = Modifier.weight(1f))
        HubButton(t("Refresh"), primary = false, enabled = idle) { scope.launch { core.browseGuilds(more = false) } }
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (hub.catalogLoading) {
            Description(t("Loading guilds…"), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        }
        if (hub.catalogLoaded && hub.catalog.isEmpty() && !hub.catalogLoading) {
            Description(
                if (filter.isBlank()) t("No more public guilds here. Try an invite or create your own.") else t("No guilds match your search."),
            )
        }
        for (entry in hub.catalog) {
            CatalogRow(entry, i18n.plural("{0} member", "{0} members", entry.memberCount), enabled = !locked && hub.ready) {
                scope.launch { core.joinGuild(entry.id) }
            }
        }
        if (hub.hasMore && hub.catalogLoaded) {
            HubButton(t("Load more"), primary = false, enabled = idle) { scope.launch { core.browseGuilds(more = true) } }
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
    InviteForm(core, hub, locked, scope)
    if (hub.busy) {
        Description(t("Waiting for the server…"), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    }
}

@Composable
private fun InviteForm(core: Core, hub: GuildHub, locked: Boolean, scope: CoroutineScope) {
    var code by rememberSaveable { mutableStateOf("") }
    val canJoin = !locked && hub.ready && code.isNotBlank()
    val join: () -> Unit = { if (canJoin) scope.launch { core.joinByInvite(code.trim()) } }
    FieldLabel(t("Have an invite code?"))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        DxTextField(
            value = code,
            onValueChange = { code = it },
            placeholder = t("Paste an invite code"),
            fontSize = 13f,
            modifier = Modifier.weight(1f),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { join() }),
        )
        HubButton(t("Join"), primary = true, enabled = canJoin) { join() }
    }
}

/** `.guild-hub-guild`: the icon text or the name's first letter, the name, the members, Join. */
@Composable
private fun CatalogRow(entry: CatalogEntry, members: String, enabled: Boolean, onJoin: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(9.dp)
    Row(
        Modifier.fillMaxWidth().border(1.dp, colors.border, shape).padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val mark = entry.icon ?: entry.name.firstOrNull()?.uppercase() ?: "?"
        Box(Modifier.size(36.dp).clip(RoundedCornerShape(10.dp)).background(colors.accentSoft), contentAlignment = Alignment.Center) {
            Text(mark, color = colors.accent, fontSize = 14.sp)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(entry.name, color = colors.text, fontSize = 13.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(members, color = colors.textDim, fontSize = 11.sp)
        }
        HubButton(t("Join"), primary = false, enabled = enabled, onClick = onJoin)
    }
}

@Composable
private fun PanelHeading(text: String) {
    Text(text, color = Ember.colors.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
}

@Composable
private fun Description(text: String, modifier: Modifier = Modifier) {
    Text(text, color = Ember.colors.textMuted, fontSize = 12.sp, lineHeight = 19.sp, modifier = modifier)
}

@Composable
private fun FieldLabel(text: String) {
    Text(text, color = Ember.colors.textMuted, fontSize = 12.sp)
}

/** `.guild-hub button`: bordered and quiet, or [primary] in the accent; 44 dp on a phone. */
@Composable
private fun HubButton(
    text: String,
    primary: Boolean,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    role: Role = Role.Button,
    onClick: () -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(7.dp)
    Box(
        modifier
            .heightIn(min = 44.dp)
            .alpha(if (enabled) 1f else 0.45f)
            .clip(shape)
            .background(if (primary) colors.accentSoft else Color.Transparent)
            .border(1.dp, if (primary) colors.accent else colors.border, shape)
            .clickable(enabled = enabled, role = role, onClick = onClick)
            .padding(horizontal = 13.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = if (primary) colors.accent else colors.textMuted, fontSize = 12.sp, textAlign = TextAlign.Center, maxLines = 1)
    }
}
