package com.discordia.app.ui.guild

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.DiscordImport
import com.discordia.app.model.DiscordImportPlan
import com.discordia.app.model.DiscordImportStep
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.TouchTarget
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** What the Discord panel asks of Add guild; [onClose] closes the sheet once the core lets it. */
class DiscordActions(
    val onToken: (String) -> Unit,
    val onFind: () -> Unit,
    val onChoose: (String) -> Unit,
    val onBack: () -> Unit,
    val onStart: () -> Unit,
    val onOpenGuild: () -> Unit,
    val onClose: () -> Unit,
)

/**
 * `DiscordImportPanel`, driven by the core's step. The token is typed here and handed over at once:
 * it never reaches saved state, so a recreated panel shows the field empty.
 */
@Composable
internal fun DiscordImportPanel(panel: DiscordImport, actions: DiscordActions) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Text(t("Bring your guild from Discord"), color = colors.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
    panel.error?.let { message ->
        val shape = RoundedCornerShape(4.dp)
        Text(
            i18n.message(message),
            color = colors.danger,
            fontSize = 12.sp,
            modifier = Modifier
                .fillMaxWidth()
                .border(1.dp, colors.danger.copy(alpha = 0.4f), shape)
                .padding(horizontal = 12.dp, vertical = 8.dp)
                .semantics { liveRegion = LiveRegionMode.Assertive },
        )
    }
    when (panel.step) {
        DiscordImportStep.Token -> TokenStep(panel, actions)
        DiscordImportStep.Servers -> {
            Label(t("Servers the bot is in"))
            for (server in panel.servers) {
                val shape = RoundedCornerShape(4.dp)
                Text(
                    server.name,
                    color = colors.text,
                    fontSize = 14.sp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = TouchTarget)
                        .clip(shape)
                        .border(1.dp, colors.border, shape)
                        .clickable(role = Role.Button) { actions.onChoose(server.id) }
                        .padding(horizontal = 12.dp, vertical = 12.dp),
                )
            }
            Quiet(t("← Back"), actions.onBack)
        }
        DiscordImportStep.Reading -> Centred(t("Reading “{0}” and fetching its pictures…", panel.reading.orEmpty()))
        DiscordImportStep.Preview -> panel.plan?.let { Preview(it, actions) }
        DiscordImportStep.Starting -> Centred(t("Starting…"))
        DiscordImportStep.Running -> panel.progress?.let { progress ->
            Column(Modifier.fillMaxWidth().padding(vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(progress.stage, color = colors.textMuted, fontSize = 12.sp)
                Box(Modifier.fillMaxWidth().height(6.dp).clip(CircleShape).background(colors.panel2)) {
                    Box(Modifier.fillMaxWidth(progress.percent.coerceIn(0, 100) / 100f).height(6.dp).background(colors.accent))
                }
                Text(t("{0} of {1}", progress.done.toString(), progress.total.toString()), color = colors.textDim, fontSize = 10.sp)
            }
        }
        DiscordImportStep.Done -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(t("Imported."), color = colors.text, fontSize = 14.sp)
            panel.summary?.let { Text(it, color = colors.textMuted, fontSize = 12.sp) }
            Text(t("Anything the server refused showed as a toast while it ran. Share an invite to bring people over."), color = colors.textDim, fontSize = 11.sp)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                Quiet(t("Close"), actions.onClose)
                Bordered(t("Open guild"), enabled = true, onClick = actions.onOpenGuild)
            }
        }
        DiscordImportStep.Failed -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            panel.failure?.let { Text(i18n.message(it), color = colors.danger, fontSize = 12.sp) }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { Quiet(t("Close"), actions.onClose) }
        }
    }
}

@Composable
private fun TokenStep(panel: DiscordImport, actions: DiscordActions) {
    val colors = Ember.colors
    var token by remember { mutableStateOf("") }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(
            t("The shape of the server comes over: name, picture, banner, channels in order, roles, emojis. Members are invited, not moved; messages stay where they are."),
            color = colors.textMuted,
            fontSize = 12.sp,
            lineHeight = 19.sp,
        )
        Step(1, t("Create a bot at discord.com/developers → New Application → Bot, and copy its token."))
        Step(2, t("Invite it to the server: OAuth2 → URL Generator, scope \"bot\", no permissions needed."))
        Step(3, t("Paste the token below. It stays on this computer and is forgotten when this closes."))
    }
    Label(t("Bot token"))
    TokenField(token, t("Bot token"), onGo = { if (panel.canFind) actions.onFind() }) {
        token = it
        actions.onToken(it)
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
        Quiet(t("Cancel"), actions.onClose)
        Bordered(if (panel.busy) t("Asking Discord…") else t("Find servers"), enabled = panel.canFind, onClick = actions.onFind)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Preview(plan: DiscordImportPlan, actions: DiscordActions) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Top) {
        plan.icon?.let { DataPicture(it, Modifier.size(48.dp).clip(RoundedCornerShape(12.dp)).border(1.dp, colors.border, RoundedCornerShape(12.dp))) }
        Column(Modifier.weight(1f)) {
            Text(plan.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            plan.description?.let { Text(it, color = colors.textMuted, fontSize = 12.sp, maxLines = 2, overflow = TextOverflow.Ellipsis) }
        }
    }
    plan.banner?.let { DataPicture(it, Modifier.fillMaxWidth().height(80.dp).clip(RoundedCornerShape(8.dp)).border(1.dp, colors.border, RoundedCornerShape(8.dp))) }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label(t("{0} channels, in this order", plan.channels.size.toString()))
        Column(Modifier.fillMaxWidth().heightIn(max = 144.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            for (channel in plan.channels) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(if (channel.voice) "🔊" else "#", color = colors.textDim, fontSize = 12.sp, fontFamily = MonoFamily, modifier = Modifier.width(16.dp))
                    Text(channel.name, color = colors.textMuted, fontSize = 12.sp, fontFamily = MonoFamily, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                    if (channel.readOnly) Text(t("read-only"), color = colors.textDim, fontSize = 12.sp, fontFamily = MonoFamily)
                    if (channel.slowmodeSecs > 0) Text(t("slow {0}s", channel.slowmodeSecs.toString()), color = colors.textDim, fontSize = 12.sp, fontFamily = MonoFamily)
                }
            }
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label(i18n.plural("{0} role", "{0} roles", plan.roles.size))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (role in plan.roles) {
                val shape = RoundedCornerShape(50)
                Text(
                    role.name,
                    color = roleArgb(role.color)?.let { Color(it) } ?: colors.text,
                    fontSize = 11.sp,
                    modifier = Modifier.clip(shape).border(1.dp, colors.border, shape).padding(horizontal = 8.dp, vertical = 2.dp),
                )
            }
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label(i18n.plural("{0} emoji", "{0} emojis", plan.emojis.size))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (emoji in plan.emojis.take(SHOWN_EMOJIS)) {
                DataPicture(emoji.image, Modifier.size(24.dp).semantics { contentDescription = ":${emoji.shortcode}:" }, ContentScale.Fit)
            }
            val more = hiddenEmojis(plan.emojis.size)
            if (more > 0) Text("+$more", color = colors.textDim, fontSize = 11.sp, modifier = Modifier.align(Alignment.CenterVertically))
        }
    }
    if (plan.skipped.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Label(t("Not imported"))
            for (line in plan.skipped) Text("• $line", color = colors.textMuted, fontSize = 12.sp)
        }
    }
    Text(t("About {0} changes, sent one at a time so the server does not throttle them.", plan.writes.toString()), color = colors.textDim, fontSize = 11.sp)
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Quiet(t("← Back"), actions.onBack)
        Bordered(t("Import"), enabled = true, onClick = actions.onStart)
    }
}

/**
 * A `data:` picture from the plan. Each pull hands over the same text again, so it is decoded once
 * per value, off the main thread, and the bitmap kept.
 */
@Composable
private fun DataPicture(url: String, modifier: Modifier, scale: ContentScale = ContentScale.Crop) {
    var bitmap by remember(url) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(url) {
        bitmap = withContext(Dispatchers.Default) {
            dataUrlBytes(url)?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }?.asImageBitmap()
        }
    }
    val shown = bitmap
    if (shown != null) Image(shown, contentDescription = null, modifier = modifier, contentScale = scale) else Box(modifier)
}

@Composable
private fun Label(text: String) {
    Text(text.uppercase(), color = Ember.colors.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.05.em)
}

@Composable
private fun Step(number: Int, text: String) {
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("$number.", color = Ember.colors.textMuted, fontSize = 12.sp, lineHeight = 19.sp)
        Text(text, color = Ember.colors.textMuted, fontSize = 12.sp, lineHeight = 19.sp)
    }
}

@Composable
private fun Centred(text: String) {
    Text(text, color = Ember.colors.textMuted, fontSize = 12.sp, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp))
}

@Composable
private fun Quiet(text: String, onClick: () -> Unit) {
    Box(Modifier.heightIn(min = TouchTarget).clickable(role = Role.Button, onClick = onClick).padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
        Text(text.uppercase(), color = Ember.colors.textDim, fontSize = 10.sp, letterSpacing = 0.05.em)
    }
}

@Composable
private fun Bordered(text: String, enabled: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text.uppercase(),
            color = if (enabled) colors.accent else colors.accent.copy(alpha = 0.3f),
            fontSize = 10.sp,
            letterSpacing = 0.05.em,
            modifier = Modifier.border(1.dp, colors.border, shape).padding(horizontal = 12.dp, vertical = 6.dp),
        )
    }
}

/** `type=password`, no autocomplete or spellcheck: the token is never shown or remembered by the keyboard. */
@Composable
private fun TokenField(value: String, label: String, onGo: () -> Unit, onValueChange: (String) -> Unit) {
    val colors = Ember.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val shape = RoundedCornerShape(4.dp)
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .border(1.dp, if (focused) colors.accent else colors.border, shape)
            .semantics { contentDescription = label },
        textStyle = TextStyle(color = colors.text, fontFamily = MonoFamily, fontSize = 12.sp),
        cursorBrush = SolidColor(colors.accent),
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go),
        keyboardActions = KeyboardActions(onGo = { onGo() }),
        interactionSource = interaction,
        decorationBox = { field -> Box(Modifier.padding(12.dp)) { field() } },
    )
}
