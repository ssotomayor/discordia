package com.discordia.app.ui.home

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.BuildConfig
import com.discordia.app.R
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Identity
import com.discordia.app.model.KnownServer
import com.discordia.app.model.RelayCount
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.components.AvatarPlaceholder
import com.discordia.app.ui.components.CtaButton
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FieldLabel
import com.discordia.app.ui.components.TouchTarget

/** `home.rs` `HomeView` on a phone: the top bar, then the way into a server. */
@Composable
fun HomeScreen(vm: AppViewModel, identity: Identity, onOpenSettings: () -> Unit) {
    val colors = Ember.colors
    val relays by vm.relays.collectAsStateWithLifecycle()
    val known by vm.knownServers.collectAsStateWithLifecycle()
    val error by vm.error.collectAsStateWithLifecycle()
    Column(
        Modifier
            .fillMaxSize()
            .background(colors.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)),
    ) {
        TopBar(identity, relays, onOpenSettings)
        Column(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(Modifier.widthIn(max = 706.dp).fillMaxWidth()) {
                Column(Modifier.padding(start = 28.dp, end = 28.dp, top = 20.dp)) {
                    Text(
                        t("Go to a server"),
                        color = colors.text,
                        fontFamily = DisplayFamily,
                        letterSpacing = DisplayTracking,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 20.sp,
                    )
                    Text(
                        t("Reconnect to your last one, or join with a code from a friend."),
                        color = colors.textMuted,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }
                Column(
                    Modifier.padding(start = 28.dp, end = 28.dp, top = 16.dp, bottom = 20.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    for (server in known) {
                        key(server.key) { KnownServerRow(server) { vm.connect(server.key) } }
                    }
                    error?.let { message ->
                        Text(
                            LocalI18n.current.message(message),
                            color = colors.danger,
                            fontSize = 12.sp,
                            modifier = Modifier.clickable(onClickLabel = t("Dismiss")) { vm.dismissError() },
                        )
                    }
                    JoinForm(onJoin = vm::join)
                }
            }
        }
        Text(
            BuildConfig.VERSION_NAME,
            color = colors.textDim,
            fontSize = 12.sp,
            textAlign = TextAlign.End,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
        )
    }
}

@Composable
private fun TopBar(identity: Identity, relays: RelayCount, onOpenSettings: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
            .heightIn(min = 66.dp)
            .padding(top = 4.dp, bottom = 9.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(64.dp), contentAlignment = Alignment.Center) {
            Image(
                painterResource(R.drawable.discordia_logo),
                contentDescription = null,
                modifier = Modifier.size(44.dp),
            )
        }
        RelayPill(relays, Modifier.padding(start = 3.dp))
        Box(Modifier.weight(1f))
        Row(horizontalArrangement = Arrangement.spacedBy(0.dp), verticalAlignment = Alignment.CenterVertically) {
            ToolButton(t("Agents"), onClick = ::agentsSeam) {
                Icon(DxIcons.Bot, contentDescription = null, tint = colors.mobileMuted, modifier = Modifier.size(19.dp))
            }
            // mobile.css drops the label at 360 px and below.
            val narrow = LocalConfiguration.current.screenWidthDp <= 360
            ToolButton(t("Social"), onClick = ::socialSeam, wide = !narrow) {
                Icon(DxIcons.Users, contentDescription = null, tint = colors.mobileMuted, modifier = Modifier.size(19.dp))
                if (!narrow) {
                    Text(t("Social"), color = colors.mobileMuted, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp))
                }
            }
            ToolButton(t("Settings"), onClick = onOpenSettings) {
                Icon(DxIcons.Gear, contentDescription = null, tint = colors.mobileMuted, modifier = Modifier.size(19.dp))
            }
            ToolButton(t("Account"), onClick = ::accountSeam) {
                AvatarPlaceholder(identity.displayName, size = 44.dp)
            }
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.mobileLine))
}

// Agents, Social and the account card arrive with their phases (#566).
private fun agentsSeam() = Unit
private fun socialSeam() = Unit
private fun accountSeam() = Unit

@Composable
private fun RelayPill(relays: RelayCount, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val dot = when {
        relays.up == 0 -> colors.danger
        relays.up < relays.total -> colors.warn
        else -> colors.up
    }
    val description = if (relays.up == 0) {
        t("No relays connected")
    } else {
        t("{0} of {1} relays connected", relays.up.toString(), relays.total.toString())
    }
    Row(
        modifier
            .heightIn(min = 44.dp)
            .clip(shape)
            .background(colorMix(colors.accent, 0.10f, Color.Transparent, 0f))
            .border(1.dp, colorMix(colors.accent, 0.28f, Color.Transparent, 0f), shape)
            .semantics(mergeDescendants = true) { contentDescription = description }
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(7.dp).clip(CircleShape).background(dot))
        Text(
            "${relays.up}/${relays.total}",
            color = colorMix(colors.accent, 0.45f, colors.text, 0.55f),
            fontSize = 12.sp,
            modifier = Modifier.padding(start = 6.dp),
        )
    }
}

@Composable
private fun ToolButton(label: String, onClick: () -> Unit, wide: Boolean = false, content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(shape)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .heightIn(min = 44.dp)
                .widthIn(min = 44.dp)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, colors.border, shape)
                .padding(horizontal = if (wide) 8.dp else 0.dp),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            content()
        }
    }
}

/** A server from `known_servers.json`, drawn like the "Last session" card in `connect.rs`. */
@Composable
private fun KnownServerRow(server: KnownServer, onConnect: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .clickable(role = Role.Button, onClick = onConnect)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(9.dp))
                .background(colorMix(colors.accent, 0.08f, colors.bg, 0.92f)),
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(colors.up))
        }
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            Text(
                server.label,
                color = colors.text,
                fontSize = 15.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                server.route,
                color = colors.textDim,
                fontFamily = MonoFamily,
                fontSize = 10.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        val pill = RoundedCornerShape(9.dp)
        Text(
            t("Reconnect →"),
            color = colors.accentStrong,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier
                .clip(pill)
                .background(colorMix(colors.accent, 0.14f, Color.Transparent, 0f))
                .border(1.dp, colorMix(colors.accent, 0.35f, Color.Transparent, 0f), pill)
                .padding(horizontal = 16.dp, vertical = 10.dp),
        )
    }
}

/** The Join tab of `connect.rs` `ConnectForm`: one field for a code or an address. */
@Composable
private fun JoinForm(onJoin: (String) -> Unit) {
    val colors = Ember.colors
    var code by rememberSaveable { mutableStateOf("") }
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        val tabs = RoundedCornerShape(11.dp)
        Box(
            Modifier
                .fillMaxWidth()
                .clip(tabs)
                .background(colors.panel2)
                .border(1.dp, colors.edge, tabs)
                .padding(4.dp),
        ) {
            Text(
                t("Join a server"),
                color = colors.text,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                textAlign = TextAlign.Center,
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(8.dp))
                    .background(colors.panelSolid)
                    .padding(vertical = 10.dp),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            FieldLabel(t("Code"))
            DxTextField(code, { code = it }, placeholder = t("purple-fox-42 or a server name"))
        }
        CtaButton(t("Connect →"), enabled = code.isNotBlank(), onClick = { onJoin(code) })
    }
}
