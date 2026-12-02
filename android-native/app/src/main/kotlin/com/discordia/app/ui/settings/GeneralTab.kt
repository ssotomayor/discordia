package com.discordia.app.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.NotificationState
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.t
import com.discordia.app.model.AppSettings
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.LanguageSelector

/** `.dxf-general-*`: a bordered card per block on a phone. */
@Composable
fun SettingsCard(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    Box(
        modifier
            .padding(top = 16.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(16.dp),
    ) {
        Column { content() }
    }
}

/** The General tab on Android: language, mobile presence, notifications and the level. */
@Composable
fun GeneralTab(vm: SettingsViewModel, language: Language, onLanguage: (Language) -> Unit) {
    val core = vm.core
    val settings by core.settings.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { vm.readNotifications() }
    SettingsHeading(t("General"))
    SettingsCard { LanguageSelector(language, onLanguage) }
    Column(Modifier.padding(top = 16.dp, bottom = 12.dp)) {
        CheckRow(t("Show that I am on mobile"), settings.showMobilePresence, core::setShowMobilePresence)
        SettingsNote(t("Show a phone icon instead of the online dot in community member lists. Turn this off to keep the dot."), indent = true)
        if (settings.mobilePresenceOnReconnect) {
            SettingsNote(t("On this server, changes apply the next time you connect."), indent = true)
        }
    }
    SettingsCard { Notifications(vm, settings) }
    SettingsCard { LevelSettings(settings, core::setPublishGlobalLevel) }
}

/** `dm_notifications::NotificationSettings`. */
@Composable
private fun Notifications(vm: SettingsViewModel, settings: AppSettings) {
    val colors = Ember.colors
    val status = vm.notifications
    Text(t("Notifications"), color = colors.text, fontWeight = FontWeight.SemiBold, fontSize = 16.sp, modifier = Modifier.semantics { heading() })
    Text(t(notificationDescription(vm.pushAvailable)), color = colors.textMuted, fontSize = 14.sp, modifier = Modifier.padding(top = 8.dp))
    Text(
        t(status.label()),
        color = colors.text,
        fontSize = 14.sp,
        modifier = Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
    )
    if (status == NotificationStatus.Known(NotificationState.Blocked)) {
        Text(t("Allow notifications in Android settings to receive DM alerts."), color = colors.textMuted, fontSize = 14.sp)
    }
    if (status == NotificationStatus.Unavailable) {
        Text(
            t("Notification settings could not be read. Try again."),
            color = colors.text,
            fontSize = 14.sp,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
        )
    }
    OutlineButton(
        t(notificationButton(status, vm.notificationsBusy)),
        onClick = vm::toggleNotifications,
        enabled = !vm.notificationsBusy && status != NotificationStatus.Loading,
        modifier = Modifier.padding(top = 12.dp),
    )
    if (status.enabled()) {
        Column(Modifier.padding(top = 12.dp)) {
            CheckRow(t("Direct messages"), vm.push.dms, { vm.flipPush(dms = true, on = it) }, size = 14f)
            CheckRow(
                t("Show message text in notifications"),
                settings.dmNotificationText,
                vm.core::setDmNotificationText,
                modifier = Modifier.padding(start = 24.dp),
                enabled = vm.push.dms,
                size = 14f,
            )
            SettingsNote(t("When off, a notification only says who wrote to you."), Modifier.padding(start = 24.dp), color = colors.textMuted, size = 14f)
            CheckRow(t("Mentions"), vm.push.mentions, { vm.flipPush(dms = false, on = it) }, size = 14f)
            if (vm.pushAvailable) {
                SettingsNote(t("When someone mentions you on a server you have opened on this phone."), Modifier.padding(start = 24.dp), color = colors.textMuted, size = 14f)
            }
            if (vm.pushFailed) {
                Text(
                    t("Could not save that choice. Try again."),
                    color = colors.text,
                    fontSize = 14.sp,
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
                )
            }
        }
    }
}

/** `ActivitySettings` on Android: only the level, since game activity is desktop's (trap 20). */
@Composable
private fun LevelSettings(settings: AppSettings, onPublish: (Boolean) -> Unit) {
    SettingsHeading(t("Level"))
    SettingsBlurb(t("Each server counts what you earned on it. Only this app can add those up across servers, so publishing the total is the only way anyone else sees one."))
    CheckRow(t("Publish my overall level to Nostr"), settings.publishGlobalLevel, onPublish)
    SettingsNote(
        t("A number and a count of servers — never which ones. Anyone reading it sees a claim your key signed, marked as self-reported, and it gates nothing anywhere."),
        indent = true,
    )
}
