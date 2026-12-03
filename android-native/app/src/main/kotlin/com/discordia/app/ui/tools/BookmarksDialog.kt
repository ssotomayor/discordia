package com.discordia.app.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.SavedGroup
import com.discordia.app.model.SavedMessage
import com.discordia.app.model.SavedMessages
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.Backdrop
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val SAVED_AT: DateTimeFormatter = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")

/** What the saved-messages dialog asks of the page. */
class BookmarkActions(
    val onRemove: (SavedGroup, SavedMessage) -> Unit,
    /** The conversation opens on the message, by the group's [SavedGroup.jumpChannelId]. */
    val onJump: (channelId: String, message: SavedMessage) -> Unit,
    val onRetry: () -> Unit,
    /** The dialog closes and the viewer opens on the picture. */
    val onImage: (String) -> Unit,
    val onClose: () -> Unit,
)

/** `BookmarksDialog` as a phone draws it (`max-width: 640px`): conversations above, their messages below. */
@Composable
fun BookmarksDialog(state: SavedMessages, actions: BookmarkActions) {
    val colors = Ember.colors
    val title = t("Saved messages")
    val shape = RoundedCornerShape(14.dp)
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    val groups = state.groups
    val active = activeGroup(groups, selected)
    val group = groups.firstOrNull { it.key == active }
    Box(Modifier.fillMaxSize()) {
        Backdrop(dim = true, onDismiss = actions.onClose)
        Box(
            Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).padding(10.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .fillMaxHeight(0.9f)
                    .heightIn(max = 680.dp)
                    .shadow(16.dp, shape)
                    .clip(shape)
                    .background(colors.panelSolid)
                    .border(1.dp, colors.border, shape)
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {})
                    .semantics { paneTitle = title },
            ) {
                Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 12.dp, bottom = 12.dp)) {
                    Column(Modifier.weight(1f).padding(top = 8.dp)) {
                        Text(title, color = colors.text, fontSize = 18.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
                        Text(
                            t("Personal copies on this device, grouped by conversation. Only your account can see them."),
                            color = colors.textMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(top = 5.dp),
                        )
                    }
                    CloseGlyph(t("Close"), enabled = true, onClick = actions.onClose)
                }
                Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
                if (state.error) {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(t("Could not access your saved messages. Try again."), color = colors.danger, fontSize = 12.sp, modifier = Modifier.weight(1f))
                        SecondaryAction(t("Retry"), actions.onRetry, enabled = !state.busy)
                    }
                }
                when {
                    !state.loaded && !state.error -> Empty(t("Loading saved messages…"))
                    groups.isEmpty() && !state.error -> Empty(t("No saved messages yet. Right-click a message to save it."))
                    else -> {
                        Conversations(groups, active) { selected = it }
                        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
                        LazyColumn(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 20.dp)) {
                            if (group != null) {
                                items(group.messages, key = { group.key + "/" + it.id }) { message ->
                                    SavedCard(group, message, removable = !state.busy && state.loaded, actions)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Empty(text: String) {
    Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
        Text(text, color = Ember.colors.textMuted, fontSize = 13.sp)
    }
}

/** The `nav`: at most 150 dp tall on a phone, scrolling past it. */
@Composable
private fun Conversations(groups: List<SavedGroup>, active: String?, onPick: (String) -> Unit) {
    val colors = Ember.colors
    val label = t("Conversations")
    Column(
        Modifier
            .fillMaxWidth()
            .heightIn(max = 150.dp)
            .verticalScroll(rememberScrollState())
            .padding(10.dp)
            .semantics { contentDescription = label },
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for (group in groups) {
            val on = group.key == active
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TouchTarget)
                    .clip(RoundedCornerShape(6.dp))
                    .background(if (on) colors.accentSoft else Color.Transparent)
                    .clickable(role = Role.Tab) { onPick(group.key) }
                    .semantics { selected = on }
                    .padding(10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(group.label, color = if (on) colors.accent else colors.textMuted, fontSize = 12.sp, modifier = Modifier.weight(1f))
                Text(group.count.toString(), color = if (on) colors.accent else colors.textMuted, fontSize = 10.sp, modifier = Modifier.alpha(0.7f))
            }
        }
    }
}

@Composable
private fun SavedCard(group: SavedGroup, message: SavedMessage, removable: Boolean, actions: BookmarkActions) {
    val colors = Ember.colors
    val zone = remember { ZoneId.systemDefault() }
    val shape = RoundedCornerShape(9.dp)
    Column(
        Modifier
            .padding(top = 14.dp)
            .fillMaxWidth()
            .clip(shape)
            .border(1.dp, colors.border, shape)
            .padding(start = 14.dp, end = 4.dp, bottom = 14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(message.authorName, color = colors.text, fontSize = 12.sp, fontWeight = FontWeight.Bold)
            val savedAt = SAVED_AT.format(Instant.ofEpochMilli(message.createdAtMillis).atZone(zone))
            val jumpTo = group.jumpChannelId
            Box(Modifier.weight(1f)) {
                if (jumpTo == null) {
                    Text(savedAt, color = colors.textDim, fontSize = 10.sp)
                } else {
                    Box(
                        Modifier
                            .heightIn(min = 32.dp)
                            .clickable(role = Role.Button, onClickLabel = t("Jump to message")) { actions.onJump(jumpTo, message) },
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        Text(savedAt, color = colors.textDim, fontSize = 10.sp, textDecoration = TextDecoration.Underline)
                    }
                }
            }
            CloseGlyph(t("Remove bookmark"), enabled = removable) { actions.onRemove(group, message) }
        }
        Column(Modifier.padding(end = 10.dp)) {
            if (message.content.isNotEmpty()) Text(message.content, color = colors.text, fontSize = 13.sp, lineHeight = 20.8.sp)
            val image = message.image
            if (image != null) {
                val description = t("attachment")
                Picture(
                    remember(image) { PictureSource.of(image) },
                    description,
                    Modifier
                        .padding(top = 12.dp)
                        .fillMaxWidth()
                        .heightIn(max = 320.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(role = Role.Image) { actions.onImage(image) },
                    contentScale = ContentScale.Fit,
                )
            }
            message.attachmentName?.let { Text("📎 $it", color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.padding(top = 10.dp)) }
        }
    }
}

@Composable
private fun CloseGlyph(label: String, enabled: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.5f)
            .clip(RoundedCornerShape(6.dp))
            .clickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label }
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text("✕", color = Ember.colors.textMuted, fontSize = 14.sp)
    }
}
