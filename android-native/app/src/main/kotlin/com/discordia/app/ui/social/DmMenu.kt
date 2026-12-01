package com.discordia.app.ui.social

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.geometry.Offset
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.t
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.PopupItem
import com.discordia.app.ui.components.PopupMenu
import com.discordia.app.ui.components.PopupNote
import com.discordia.app.ui.components.PopupSeparator

/** `DmMenuPopover`: the conversation's name, and muting it. [at] is in the overlay's coordinates. */
@Composable
fun DmMenu(core: Core, channelId: String, at: Offset, onClose: () -> Unit) {
    val dms by core.dms.collectAsStateWithLifecycle()
    val dm = dms.firstOrNull { it.channelId == channelId }
    if (dm == null) {
        LaunchedEffect(channelId) { onClose() }
        return
    }
    BackEntry(BackPriority.OVERLAY) { onClose() }
    PopupMenu(at, onDismiss = onClose) {
        PopupNote(dm.name, color = Ember.colors.textMuted)
        PopupSeparator()
        PopupItem(if (dm.muted) t("Unmute this conversation") else t("Mute this conversation")) {
            core.setDmMuted(channelId, !dm.muted)
            onClose()
        }
    }
}
