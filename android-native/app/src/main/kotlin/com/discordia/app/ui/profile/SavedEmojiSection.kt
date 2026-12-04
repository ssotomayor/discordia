package com.discordia.app.ui.profile

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.theme.Ember
import com.discordia.app.theme.LocalUiSizes
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.SectionLabel

/** `SavedEmojiSection`: my saved emoji with the guild each came from; removing one is immediate. */
@Composable
fun SavedEmojiSection(core: Core, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val saved by core.savedEmoji.collectAsStateWithLifecycle()
    val size = (22 * LocalUiSizes.current.emojiScale).coerceIn(18f, 40f).dp
    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Saved emoji"))
        if (saved.isNotEmpty()) {
            GroupedList(dividerInset = 14.dp + 40.dp + 12.dp) {
                for (emoji in saved) {
                    key(emoji.media) {
                        val code = ":${emoji.savedAs ?: emoji.shortcode}:"
                        GroupedRow(
                            code,
                            subtitle = emoji.guildName.ifBlank { null },
                            leading = {
                                Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
                                    Picture(PictureSource.of(emoji.media), code, Modifier.size(size))
                                }
                            },
                        ) {
                            IconAction(DxIcons.Trash, t("Remove from my emoji"), { core.removeSavedEmoji(emoji.media) }, tint = colors.textDim)
                        }
                    }
                }
            }
        }
        Text(
            t("Long-press a guild's emoji in the picker to keep it here. Saved emoji work in DMs."),
            color = colors.textDim,
            fontSize = 12.sp,
            lineHeight = 17.sp,
        )
    }
}
