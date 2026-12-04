package com.discordia.app.ui.identity

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.StringKey
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.TouchTarget

/** Each language under its own name, so it can be found from any other. */
private val LANGUAGES = listOf(
    Language.System to StringKey("Use system language"),
    Language.English to StringKey("English"),
    Language.Spanish to StringKey("Español"),
    Language.Portuguese to StringKey("Português (Brasil)"),
    Language.ChineseSimplified to StringKey("简体中文"),
    Language.Japanese to StringKey("日本語"),
)

/** The language picker as a corner chip: most people never change it, so it stays out of the way. */
@Composable
internal fun LanguageChip(current: Language, onSelect: (Language) -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    var open by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(20.dp)
    val shown = if (current == Language.System) t("System") else t(LANGUAGES.first { it.first == current }.second)
    Box(modifier) {
        Box(
            Modifier
                .heightIn(min = TouchTarget)
                .clickable(role = Role.Button, onClickLabel = t("Language")) { open = true },
            contentAlignment = Alignment.Center,
        ) {
            Row(
                Modifier.clip(shape).border(1.dp, colors.border, shape).padding(horizontal = 12.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(DxIcons.Globe, contentDescription = t("Language"), tint = colors.textMuted, modifier = Modifier.size(16.dp))
                Text(shown, color = colors.textMuted, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Icon(DxIcons.ChevronDown, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(16.dp))
            }
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.background(colors.panelSolid)) {
            for ((language, label) in LANGUAGES) {
                DropdownMenuItem(
                    text = { Text(t(label), color = if (language == current) colors.accent else colors.text) },
                    onClick = {
                        open = false
                        if (language != current) onSelect(language)
                    },
                )
            }
        }
    }
}
