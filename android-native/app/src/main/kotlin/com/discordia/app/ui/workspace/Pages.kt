package com.discordia.app.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.Guild
import com.discordia.app.model.Member
import com.discordia.app.model.Message
import com.discordia.app.model.MessageWindow
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.AvatarPlaceholder
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.TouchTarget
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** `channels.rs` `ChannelsColumn` for a guild; the DM list replaces it in DM mode. */
@Composable
fun ChannelsColumn(
    guild: Guild?,
    channels: List<Channel>,
    selectedChannel: String?,
    connecting: Boolean,
    onPickChannel: (Channel) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Ember.colors
    Column(modifier.fillMaxSize().background(colors.panelSolid)) {
        Row(
            Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 13.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                guild?.name ?: "",
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.SemiBold,
                fontSize = 16.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() },
            )
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.mobileLine))
        val ordered = remember(channels, guild) {
            channels.filter { it.guildId == guild?.id }.sortedWith(compareBy<Channel> { it.position }.thenBy { it.name })
        }
        Column(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            if (ordered.isNotEmpty()) {
                for (channel in ordered) {
                    key(channel.id) { ChannelRow(channel, channel.id == selectedChannel) { onPickChannel(channel) } }
                }
            } else if (connecting) {
                Hint(t("Connecting…"))
            } else {
                Hint(t("No channels yet."))
            }
        }
        AccountPanelSeam()
    }
}

/** The account, mic and sound controls at the column's foot come with the voice phase. */
@Composable
private fun AccountPanelSeam() {
}

@Composable
private fun Hint(text: String) {
    Text(text, color = Ember.colors.textDim, fontSize = 12.sp, modifier = Modifier.padding(8.dp))
}

@Composable
private fun ChannelRow(channel: Channel, selected: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    when (channel.kind) {
        ChannelKind.Divider, ChannelKind.Category -> Text(
            channel.name.uppercase(),
            color = colors.textDim,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 0.1.sp,
            modifier = Modifier
                .padding(start = 8.dp, top = 14.dp, bottom = 4.dp)
                .semantics { heading() },
        )
        ChannelKind.Text, ChannelKind.Voice -> {
            val shape = RoundedCornerShape(12.dp)
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TouchTarget)
                    .clip(shape)
                    .background(if (selected) colors.accentSoft else Color.Transparent)
                    .clickable(role = Role.Button, onClick = onClick)
                    .semantics { this.selected = selected }
                    .padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val tint = if (selected) colors.text else colors.mobileMuted
                if (channel.kind == ChannelKind.Voice) {
                    Icon(DxIcons.Speaker, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
                } else {
                    Text("#", color = colors.textDim, fontSize = 16.sp, modifier = Modifier.width(16.dp))
                }
                Text(
                    channel.name,
                    color = tint,
                    fontSize = 14.sp,
                    fontWeight = if (selected) FontWeight.Medium else FontWeight.Normal,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
        }
    }
}

/** The Chat page: the open channel's history, read-only for now. */
@Composable
fun ChatPane(channel: Channel?, window: MessageWindow, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    Column(modifier.fillMaxSize().background(colors.bg)) {
        MediaSeam()
        if (channel == null) {
            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                Text(t("Pick a conversation"), color = colors.textDim, fontSize = 13.sp)
            }
        } else {
            ChannelHeader(channel)
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when {
                    window.channelId != channel.id -> Unit
                    window.loading -> Centered(t("Loading messages…"))
                    window.messages.isEmpty() -> Centered(t("No messages yet."))
                    else -> key(channel.id) { MessageList(window.messages) }
                }
            }
            ComposerSeam()
        }
    }
}

@Composable
private fun ChannelHeader(channel: Channel) {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("#", color = colors.textDim, fontSize = 16.sp)
        Text(
            channel.name,
            color = colors.text,
            fontWeight = FontWeight.SemiBold,
            fontSize = 15.sp,
            maxLines = 1,
            modifier = Modifier.padding(start = 6.dp).semantics { heading() },
        )
        channel.topic?.let {
            Text(
                it,
                color = colors.textDim,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = 10.dp),
            )
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
}

/** Camera and screen previews above the chat (`MobileMedia`) come with the voice phase. */
@Composable
private fun MediaSeam() {
}

/** The composer comes with the chat phase: emoji chips and mentions make it its own piece of work. */
@Composable
private fun ComposerSeam() {
}

@Composable
private fun Centered(text: String) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text(text, color = Ember.colors.textDim, fontSize = 13.sp)
    }
}

@Composable
private fun MessageList(messages: List<Message>) {
    val newestFirst = remember(messages) { messages.asReversed() }
    val time = remember { DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withZone(ZoneId.systemDefault()) }
    LazyColumn(
        state = rememberLazyListState(),
        reverseLayout = true,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(vertical = 8.dp),
    ) {
        items(newestFirst, key = { it.id }) { message -> MessageRow(message, time.format(Instant.ofEpochMilli(message.createdAtMillis))) }
    }
}

@Composable
private fun MessageRow(message: Message, time: String) {
    val colors = Ember.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp)) {
        AvatarPlaceholder(message.authorName, size = 36.dp, fontSize = 14f)
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Row(verticalAlignment = Alignment.Bottom) {
                Text(
                    message.authorName,
                    color = colors.text,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 14.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Text(time, color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(start = 8.dp))
            }
            Text(message.text, color = colors.text, fontSize = 14.sp, lineHeight = 20.sp)
        }
    }
}

/** The Members page: composed only while selected or swiped into view. */
@Composable
fun MembersPane(members: List<Member>, onBackToChat: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Column(modifier.fillMaxSize().background(colors.panelSolid)) {
        Row(Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clickable(role = Role.Button, onClick = onBackToChat)
                    .padding(horizontal = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text("← " + t("Back to chat"), color = colors.accent, fontSize = 12.sp)
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        val (online, offline) = remember(members) { members.partition { it.online } }
        LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
            if (members.isEmpty()) {
                item { Hint(t("No members")) }
            }
            if (online.isNotEmpty()) {
                item(key = "online") { GroupHeader(i18n.t("Online — {0}", online.size.toString())) }
                items(online, key = { "on-" + it.pubkey }) { MemberRow(it) }
            }
            if (offline.isNotEmpty()) {
                item(key = "offline") { GroupHeader(i18n.t("Offline — {0}", offline.size.toString())) }
                items(offline, key = { "off-" + it.pubkey }) { MemberRow(it) }
            }
        }
    }
}

@Composable
private fun GroupHeader(text: String) {
    Text(
        text.uppercase(),
        color = Ember.colors.textDim,
        fontSize = 10.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 4.dp)
            .semantics { heading() },
    )
}

@Composable
private fun MemberRow(member: Member) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box {
            AvatarPlaceholder(member.name, size = 32.dp)
            if (member.online) {
                Box(
                    Modifier
                        .align(Alignment.BottomEnd)
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(colors.panelSolid)
                        .padding(2.dp)
                        .clip(CircleShape)
                        .background(colors.up),
                )
            }
        }
        Text(
            member.name,
            color = if (member.online) colors.text else colors.textDim,
            fontSize = 14.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = 10.dp),
        )
    }
}
