package com.discordia.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.StringKey
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember

private val OPTIONS = listOf(
    Language.System to StringKey("Use system language"),
    Language.English to StringKey("English"),
    Language.Spanish to StringKey("Español"),
    Language.Portuguese to StringKey("Português (Brasil)"),
    Language.ChineseSimplified to StringKey("简体中文"),
    Language.Japanese to StringKey("日本語"),
)

/** `i18n::LanguageSelector`, stacked: label above the full-width list. */
@Composable
fun LanguageSelector(current: Language, onSelect: (Language) -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    var open by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(8.dp)
    val selected = OPTIONS.firstOrNull { it.first == current } ?: OPTIONS.first()
    Column(modifier) {
        Text(t("Language"), color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.padding(bottom = 8.dp))
        Box {
            Box(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TouchTarget)
                    .clip(shape)
                    .background(colors.panel2)
                    .border(1.dp, colors.border, shape)
                    .clickable(role = Role.Button, onClickLabel = t("Language")) { open = true }
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(t(selected.second), color = colors.text, fontSize = 16.sp)
            }
            DropdownMenu(
                expanded = open,
                onDismissRequest = { open = false },
                modifier = Modifier.background(colors.panelSolid),
            ) {
                for ((language, label) in OPTIONS) {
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
}
