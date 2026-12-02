package com.discordia.app.ui.media

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.discordia.app.model.VideoKind
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons

/**
 * Where [pubkey]'s [kind] of video is drawn; my own pubkey is my local preview. A placeholder
 * until the native renderer replaces this file.
 */
@Composable
fun VideoSurface(pubkey: String, kind: VideoKind, modifier: Modifier) {
    Box(modifier.background(Color.Black), contentAlignment = Alignment.Center) {
        Icon(
            if (kind == VideoKind.Camera) DxIcons.Camera else DxIcons.Screen,
            contentDescription = null,
            tint = Ember.colors.textDim,
            modifier = Modifier.size(28.dp),
        )
    }
}
