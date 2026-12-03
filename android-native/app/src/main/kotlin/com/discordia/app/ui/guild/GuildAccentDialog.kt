package com.discordia.app.ui.guild

import androidx.compose.runtime.Composable
import com.discordia.app.i18n.t
import com.discordia.app.model.Guild
import com.discordia.app.ui.appearance.AccentPalette

/** `GuildAccentDialog`: the personal palette, staged until Apply; whether it shows for me is trap 21's. */
@Composable
fun GuildAccentDialog(guild: Guild, onApply: (String?) -> Unit, onClose: () -> Unit) {
    AccentPalette(
        initial = guild.accent?.let(::argbHex),
        onCancel = onClose,
        onApply = { hex ->
            onApply(hex)
            onClose()
        },
        title = t("Guild accent"),
    )
}
