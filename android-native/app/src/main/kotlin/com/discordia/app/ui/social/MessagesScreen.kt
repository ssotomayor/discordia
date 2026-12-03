package com.discordia.app.ui.social

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.R
import com.discordia.app.i18n.t
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.call.CallPanel
import com.discordia.app.ui.call.CallViewModel
import com.discordia.app.ui.chat.ChatNav
import com.discordia.app.ui.chat.ChatPane
import com.discordia.app.ui.chat.ChatViewModel
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.home.HomeViewModel

/**
 * The Messages tab: the list or one conversation, with the call panel under either. Back leaves
 * the conversation first (`SOCIAL_CHAT`), then the tab (`SCREEN`, in the shell).
 */
@Composable
fun MessagesScreen(home: HomeViewModel, onLeave: () -> Unit, modifier: Modifier = Modifier) {
    val core = home.core
    val chatVm: ChatViewModel = viewModel(factory = AppViewModel.Factory)
    val calls: CallViewModel = viewModel(factory = AppViewModel.Factory)
    val selection by core.selection.collectAsStateWithLifecycle()

    BackEntry(BackPriority.SOCIAL_CHAT, enabled = home.chat) { home.showChat(false) }
    // A conversation chosen anywhere (a notification, the list, a profile's Message) opens it here.
    var previous by remember { mutableStateOf(selection.channelId) }
    LaunchedEffect(selection.channelId) {
        val current = selection.channelId
        if (current != previous) {
            previous = current
            home.showChat(current != null)
        }
    }

    BoxWithConstraints(modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).imePadding()) {
        val callReach = maxHeight * 0.4f
        Column(Modifier.fillMaxSize()) {
            if (home.chat) {
                ConversationBar(onBack = { home.showChat(false) }, onClose = onLeave)
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    if (selection.channelId != null) {
                        ChatPane(chatVm, ChatNav(onBack = { home.showChat(false) }))
                    } else {
                        Placeholder(core.dms.collectAsStateWithLifecycle().value.isNotEmpty())
                    }
                }
            } else {
                SocialPanel(core, onClose = onLeave, onOpen = { home.showChat(true) }, modifier = Modifier.weight(1f))
            }
            Box(Modifier.fillMaxWidth().heightIn(max = callReach).verticalScroll(rememberScrollState())) {
                CallPanel(calls, embedded = true)
            }
        }
    }
}

@Composable
private fun ConversationBar(onBack: () -> Unit, onClose: () -> Unit) {
    val colors = Ember.colors
    Column {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier
                    .sizeIn(minHeight = TouchTarget, minWidth = TouchTarget)
                    .clickable(role = Role.Button, onClick = onBack),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text("← " + t("Social"), color = colors.accent, fontSize = 14.sp)
            }
            Box(Modifier.weight(1f))
            Box(
                Modifier
                    .sizeIn(minHeight = TouchTarget, minWidth = TouchTarget)
                    .clickable(role = Role.Button, onClick = onClose),
                contentAlignment = Alignment.Center,
            ) {
                Text(t("Close"), color = colors.text, fontSize = 14.sp)
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
    }
}

/** `TalkPane` with nothing selected: what this place is, before any server. */
@Composable
private fun Placeholder(anyDms: Boolean) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(16.dp)
    Column(
        Modifier.fillMaxSize().padding(40.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            Modifier
                .size(56.dp)
                .clip(shape)
                .background(Brush.linearGradient(listOf(colorMix(colors.accent, 0.12f, colors.panel2, 0.88f), colors.panel2)))
                .border(1.dp, colors.edgeStrong, shape),
            contentAlignment = Alignment.Center,
        ) {
            Image(painterResource(R.drawable.discordia_logo), contentDescription = null, modifier = Modifier.size(22.dp))
        }
        Text(
            if (anyDms) t("Pick a conversation") else t("Your messages, before any server"),
            color = colors.text,
            fontFamily = DisplayFamily,
            letterSpacing = DisplayTracking,
            fontWeight = FontWeight.SemiBold,
            fontSize = 20.sp,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = 20.dp),
        )
        Text(
            if (anyDms) {
                t("Yours are on the left. They travel with your key, so they will still be here whichever server you go to next.")
            } else {
                t("They are signed by your key and carried by relays, so they belong to you rather than to whoever you are connected to. Paste someone's npub on the left to start one.")
            },
            color = colors.textMuted,
            fontSize = 13.5.sp,
            lineHeight = 21.sp,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = 8.dp).widthIn(max = 400.dp),
        )
    }
}
