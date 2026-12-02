package com.discordia.app.ui.profile

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.StringKey
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.CropShape
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.ProfileDraft
import com.discordia.app.model.truncateUsername
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.home.BlobServerField
import com.discordia.app.ui.home.FileServerField
import com.discordia.app.ui.settings.CheckRow

/** `IMAGE_HELP`. */
private val IMAGE_HELP = StringKey("PNG, JPEG, GIF or WebP. Originals: avatars up to 8 MB, banners up to 10 MB. Up to 2 MiB once cropped.")

/** The three statuses a profile can set, by id. */
private val STATUSES = listOf("online" to StringKey("Online"), "away" to StringKey("Away"), "dnd" to StringKey("Do not disturb"))

/** A profile picture is the core's: its current sentinel, or a file its cropper wrote. */
fun profilePicture(raw: String?): PictureSource? = when {
    raw == null -> null
    raw.startsWith("/") -> PictureSource.Local(raw)
    else -> PictureSource.of(raw)
}

/** `profiles::ProfileEditor`, opened from the account row; its crop editor sits above it. */
@Composable
fun ProfileEditor(vm: ProfileViewModel) {
    val draft = vm.draft ?: return
    BackEntry(BackPriority.OVERLAY, onBack = vm::close)
    ModalCard(onDismiss = vm::close, maxWidth = 320.dp) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
            Fields(vm, draft)
        }
    }
    vm.cropping?.let { crop ->
        CropEditor(vm.core, crop.path, crop.shape, onCancel = vm::resetImages, onApply = vm::cropped)
    }
}

@Composable
private fun Fields(vm: ProfileViewModel, draft: ProfileDraft) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Text(t("Edit profile"), color = colors.accent, fontSize = 14.sp, modifier = Modifier.padding(bottom = 12.dp))
    if (vm.canRename) {
        Text(t("Display name"), color = colors.textMuted, fontSize = 12.sp)
        DxTextField(draft.name, { name -> vm.update { it.copy(name = truncateUsername(name)) } }, Modifier.padding(top = 4.dp))
        Text(t("This changes your account name across Discordia."), color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp, bottom = 12.dp))
    }
    Row(Modifier.padding(bottom = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        val shape = RoundedCornerShape(6.dp)
        Box(Modifier.size(64.dp).clip(shape).border(1.dp, colors.border, shape), contentAlignment = Alignment.Center) {
            val avatar = profilePicture(draft.avatar)
            if (avatar != null) {
                Picture(avatar, t("avatar preview"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            } else {
                Text(t("none"), color = colors.textDim, fontSize = 12.sp)
            }
        }
        Column {
            SmallButton(t("Choose image"), colors.accent, bordered = true) { vm.pick(CropShape.Square) }
            if (draft.avatar != null) {
                SmallButton(t("Remove"), colors.textDim, bordered = false) {
                    vm.resetImages()
                    vm.update { it.copy(avatar = null) }
                }
            }
        }
    }
    Caption(t("Banner"))
    val bannerShape = RoundedCornerShape(6.dp)
    Box(
        Modifier.fillMaxWidth().height(64.dp).clip(bannerShape).background(colors.accentSoft).border(1.dp, colors.border, bannerShape),
        contentAlignment = Alignment.Center,
    ) {
        val banner = profilePicture(draft.banner)
        if (banner != null) {
            Picture(banner, t("banner preview"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        } else {
            Text(t("no banner"), color = colors.textDim, fontSize = 12.sp)
        }
    }
    Row(Modifier.padding(top = 4.dp, bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SmallButton(t("Choose banner"), colors.accent, bordered = true) { vm.pick(CropShape.Banner) }
        if (draft.banner != null) {
            SmallButton(t("Remove"), colors.textDim, bordered = false) {
                vm.resetImages()
                vm.update { it.copy(banner = null) }
            }
        }
    }
    Caption(t("Status"))
    Row(Modifier.padding(bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        for ((id, label) in STATUSES) {
            StatusChip(t(label), statusColor(id), draft.status == id) { vm.update { it.copy(status = id) } }
        }
    }
    DxTextField(
        draft.customStatus,
        { text -> vm.update { it.copy(customStatus = text.take(80)) } },
        Modifier.padding(bottom = 12.dp),
        placeholder = t("Custom status (optional)"),
    )
    DxTextField(
        draft.bio,
        { text -> vm.update { it.copy(bio = text.take(280)) } },
        Modifier.heightIn(min = 80.dp),
        placeholder = t("Bio (optional)"),
        singleLine = false,
        minLines = 3,
    )
    if (vm.ownsGuild || vm.operator) {
        Column(Modifier.padding(top = 8.dp)) {
            if (vm.ownsGuild) {
                CheckRow(t("Show a crown on guilds I own"), draft.showCrown, { on -> vm.update { it.copy(showCrown = on) } }, size = 11f)
            }
            if (vm.operator) {
                CheckRow(t("Show that I run this server"), draft.showOperator, { on -> vm.update { it.copy(showOperator = on) } }, size = 11f)
            }
        }
    }
    SavedEmoji(vm)
    Text(t(IMAGE_HELP), color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 8.dp))
    vm.error?.let { Text(i18n.message(it), color = colors.danger, fontSize = 10.sp, modifier = Modifier.padding(top = 8.dp)) }
    Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
        SmallButton(t("Cancel"), colors.textDim, bordered = false, onClick = vm::close)
        SmallButton(t("Save"), colors.accent, bordered = true, enabled = !(vm.canRename && draft.name.isBlank()), onClick = vm::save)
    }
}

@Composable
private fun statusColor(id: String): Color = when (id) {
    "online" -> Ember.colors.success
    "away" -> Ember.colors.warn
    else -> Ember.colors.danger
}

@Composable
private fun StatusChip(label: String, dot: Color, selected: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(Modifier.heightIn(min = TouchTarget).clickable(role = Role.Button, onClick = onClick).semantics { this.selected = selected }, contentAlignment = Alignment.Center) {
        Row(
            Modifier.border(1.dp, if (selected) colors.accent else colors.border, shape).padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(dot))
            Text(label, color = if (selected) colors.text else colors.textMuted, fontSize = 11.sp)
        }
    }
}

/** `SavedEmojiSection`: my saved emoji with where each came from, and where their pictures go. */
@Composable
private fun SavedEmoji(vm: ProfileViewModel) {
    val core = vm.core
    val colors = Ember.colors
    val saved by core.savedEmoji.collectAsStateWithLifecycle()
    val servers by core.blobServers.collectAsStateWithLifecycle()
    Box(Modifier.padding(top = 12.dp).fillMaxWidth().height(1.dp).background(colors.border))
    Column(Modifier.padding(top = 12.dp)) {
        Caption(t("Saved emoji"))
        if (saved.isEmpty()) {
            Text(t("Right-click a guild's emoji in a picker to keep it here. Saved emoji work in DMs."), color = colors.textDim, fontSize = 12.sp)
        }
        for (emoji in saved) SavedRow(emoji) { core.removeSavedEmoji(emoji.media) }
        Column(Modifier.padding(top = 8.dp)) {
            BlobServerField(servers, core::setEmojiServer, core::addEmojiServer, core::removeBlobServer)
            FileServerField(servers, core::setDmFileServer, core::addDmFileServer)
        }
    }
}

@Composable
private fun SavedRow(emoji: CustomEmoji, onRemove: () -> Unit) {
    val colors = Ember.colors
    val code = ":${emoji.savedAs ?: emoji.shortcode}:"
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(Modifier.width(24.dp), contentAlignment = Alignment.Center) {
            Picture(PictureSource.of(emoji.media), code, Modifier.size(20.dp))
        }
        Text(code, color = colors.text, fontFamily = MonoFamily, fontSize = 12.sp)
        Text(emoji.guildName, color = colors.textDim, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
        IconAction(DxIcons.Close, t("Remove from my emoji"), onRemove, tint = colors.textDim, iconSize = 12.dp)
    }
}

@Composable
private fun Caption(text: String) {
    Text(text.uppercase(), color = Ember.colors.textMuted, fontSize = 10.sp, letterSpacing = 0.05.em, modifier = Modifier.padding(bottom = 4.dp))
}

@Composable
private fun SmallButton(text: String, color: Color, bordered: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.5f)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text.uppercase(),
            color = color,
            fontSize = 10.sp,
            letterSpacing = 0.05.em,
            modifier = Modifier
                .then(if (bordered) Modifier.border(1.dp, colors.border, shape) else Modifier)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        )
    }
}
