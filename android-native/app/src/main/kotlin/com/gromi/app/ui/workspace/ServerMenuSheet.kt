package com.gromi.app.ui.workspace

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.gromi.app.i18n.t
import com.gromi.app.theme.Ember
import com.gromi.app.ui.components.BottomSheet
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.GroupedRow
import com.gromi.app.ui.components.RowChevron

/** The server chip's menu: how this connection is doing, the server's own settings for its operator, and the way out. */
@Composable
fun ServerMenuSheet(
    label: String,
    operator: Boolean,
    onConnection: () -> Unit,
    onServerSettings: () -> Unit,
    onDisconnect: () -> Unit,
    onClose: () -> Unit,
) {
    val colors = Ember.colors
    BottomSheet(onDismiss = onClose, title = label) {
        Column(Modifier.padding(start = 6.dp, end = 6.dp, bottom = 6.dp)) {
            GroupedRow(t("Your connection"), icon = DxIcons.SignalGood, minHeight = 52.dp, onClick = onConnection) { RowChevron() }
            if (operator) {
                GroupedRow(t("Server Settings"), icon = DxIcons.Server, minHeight = 52.dp, onClick = onServerSettings) { RowChevron() }
            }
            GroupedRow(t("Disconnect"), icon = DxIcons.Unplug, color = colors.danger, iconTint = colors.danger, minHeight = 52.dp, onClick = onDisconnect)
        }
    }
}
