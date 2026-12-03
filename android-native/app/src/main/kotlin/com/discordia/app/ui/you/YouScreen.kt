package com.discordia.app.ui.you

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.BuildConfig
import com.discordia.app.i18n.t
import com.discordia.app.model.Identity
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.agents.AgentsViewModel
import com.discordia.app.ui.appearance.AppearanceViewModel
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.RowChevron
import com.discordia.app.ui.components.ScreenTitle
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.home.AccountCard
import com.discordia.app.ui.home.AccountViewModel

/** The You tab: the account and its key, then the app's own settings. */
@Composable
fun YouScreen(vm: AppViewModel, identity: Identity, onOpenSettings: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val account: AccountViewModel = viewModel(factory = AppViewModel.Factory)
    val appearance: AppearanceViewModel = viewModel(factory = AppViewModel.Factory)
    val agents: AgentsViewModel = viewModel(factory = AppViewModel.Factory)
    Column(modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).imePadding()) {
        ScreenTitle(t("You"))
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.widthIn(max = 706.dp).fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 20.dp),
                verticalArrangement = Arrangement.spacedBy(18.dp),
            ) {
                AccountCard(account, identity, Modifier.fillMaxWidth())
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SectionLabel(t("App"))
                    GroupedList(dividerInset = 47.dp) {
                        GroupedRow(t("Settings"), icon = DxIcons.Gear, onClick = onOpenSettings) { RowChevron() }
                        GroupedRow(t("Appearance"), icon = DxIcons.Palette, onClick = { appearance.show(true) }) { RowChevron() }
                        GroupedRow(t("Agents"), icon = DxIcons.Bot, onClick = agents::show) { RowChevron() }
                    }
                }
                Text(
                    BuildConfig.VERSION_NAME,
                    color = colors.textDim,
                    fontFamily = MonoFamily,
                    fontSize = 11.sp,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}
