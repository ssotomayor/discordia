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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.StringKey
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.CropShape
import com.discordia.app.model.ProfileDraft
import com.discordia.app.model.truncateUsername
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FullPage
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.PageHeader
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.SegmentedControl
import com.discordia.app.ui.components.SwitchRow
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.initialOf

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

/** `profiles::ProfileEditor` as a page of its own, shown while a draft is open; its crop editor sits above it. */
@Composable
fun ProfileEditor(vm: ProfileViewModel) {
    val draft = vm.draft ?: return
    val colors = Ember.colors
    BackEntry(BackPriority.OVERLAY, onBack = vm::close)
    FullPage {
        PageHeader(t("Edit profile"), onBack = vm::close, backIcon = DxIcons.Close, backLabel = t("Close")) {
            SaveButton(enabled = !(vm.canRename && draft.name.isBlank()), onClick = vm::save)
        }
        vm.error?.let {
            Text(
                LocalI18n.current.message(it),
                color = colors.danger,
                fontSize = 12.5.sp,
                lineHeight = 18.sp,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.widthIn(max = 560.dp).fillMaxWidth().padding(start = 16.dp, top = 4.dp, end = 16.dp, bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Pictures(vm, draft)
                Fields(vm, draft)
            }
        }
    }
    vm.cropping?.let { crop ->
        CropEditor(vm.core, crop.path, crop.shape, onCancel = vm::resetImages, onApply = vm::cropped)
    }
}

@Composable
private fun SaveButton(enabled: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Box(
        Modifier.heightIn(min = TouchTarget).clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .heightIn(min = 44.dp)
                .clip(shape)
                .then(if (enabled) Modifier.background(colors.accent) else Modifier.background(colors.panel2).border(1.dp, colors.border, shape))
                .padding(horizontal = 16.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(t("Save"), color = if (enabled) colors.onAccent else colors.textDim, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

/** The banner with the avatar over its lower edge, each carrying its own change and remove buttons. */
@Composable
private fun Pictures(vm: ProfileViewModel, draft: ProfileDraft) {
    val colors = Ember.colors
    val bannerShape = RoundedCornerShape(16.dp)
    Box(Modifier.fillMaxWidth().height(BANNER_HEIGHT + TouchTarget)) {
        Box(
            Modifier.fillMaxWidth().height(BANNER_HEIGHT).clip(bannerShape).background(colors.accentSoft).border(1.dp, colors.border, bannerShape),
            contentAlignment = Alignment.Center,
        ) {
            val banner = profilePicture(draft.banner)
            if (banner != null) {
                Picture(banner, t("banner preview"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            } else {
                Text(t("no banner"), color = colors.textDim, fontSize = 12.sp)
            }
            Row(Modifier.align(Alignment.TopEnd).padding(4.dp)) {
                OnPictureButton(DxIcons.Photo, t("Change banner")) { vm.pick(CropShape.Banner) }
                if (draft.banner != null) {
                    OnPictureButton(DxIcons.Trash, t("Remove banner")) {
                        vm.resetImages()
                        vm.update { it.copy(banner = null) }
                    }
                }
            }
        }
        Row(Modifier.align(Alignment.BottomStart).padding(start = 14.dp), verticalAlignment = Alignment.Bottom) {
            AvatarPreview(draft) { vm.pick(CropShape.Square) }
            if (draft.avatar != null) {
                OnPictureButton(DxIcons.Trash, t("Remove avatar"), Modifier.padding(start = 6.dp)) {
                    vm.resetImages()
                    vm.update { it.copy(avatar = null) }
                }
            }
        }
    }
}

private val BANNER_HEIGHT = 88.dp

@Composable
private fun AvatarPreview(draft: ProfileDraft, onPick: () -> Unit) {
    val colors = Ember.colors
    val change = t("Change avatar")
    Box(
        Modifier
            .size(72.dp)
            .clip(RoundedCornerShape(20.dp))
            .background(colors.bgSolid)
            .clickable(role = Role.Button, onClickLabel = change, onClick = onPick)
            .padding(4.dp),
    ) {
        val inner = RoundedCornerShape(16.dp)
        Box(
            Modifier.fillMaxSize().clip(inner).background(colors.bg2).border(1.dp, colors.border, inner),
            contentAlignment = Alignment.Center,
        ) {
            val avatar = profilePicture(draft.avatar)
            if (avatar != null) {
                Picture(avatar, t("avatar preview"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            } else {
                Text(initialOf(draft.name), color = colors.accent, fontFamily = DisplayFamily, fontWeight = FontWeight.Bold, fontSize = 26.sp)
            }
        }
        Box(
            Modifier.align(Alignment.BottomEnd).size(26.dp).clip(RoundedCornerShape(9.dp)).background(colors.accent),
            contentAlignment = Alignment.Center,
        ) {
            Icon(DxIcons.Edit, contentDescription = change, tint = colors.onAccent, modifier = Modifier.size(14.dp))
        }
    }
}

/** A button over a picture: 48 dp to touch, drawn as a smaller dark chip so the picture stays readable. */
@Composable
private fun OnPictureButton(icon: ImageVector, label: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val colors = Ember.colors
    Box(
        modifier.size(TouchTarget).clickable(role = Role.Button, onClickLabel = label, onClick = onClick).semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(colors.bgSolid.copy(alpha = 0.75f)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = colors.text, modifier = Modifier.size(20.dp))
        }
    }
}

@Composable
private fun Fields(vm: ProfileViewModel, draft: ProfileDraft) {
    val colors = Ember.colors
    if (vm.canRename) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            SectionLabel(t("Display name"))
            DxTextField(draft.name, { name -> vm.update { it.copy(name = truncateUsername(name)) } }, fontSize = 15f)
            Text(
                t("Changes your name everywhere in Discordia. Your key stays the same."),
                color = colors.textDim,
                fontSize = 11.5.sp,
                lineHeight = 16.sp,
            )
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionLabel(t("Status"))
        SegmentedControl(
            options = STATUSES.map { (id, label) -> id to t(label) },
            selected = draft.status,
            onSelect = { id -> vm.update { it.copy(status = id) } },
            modifier = Modifier.fillMaxWidth(),
            fill = true,
        )
        DxTextField(
            draft.customStatus,
            { text -> vm.update { it.copy(customStatus = text.take(80)) } },
            placeholder = t("Custom status (optional)"),
        )
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionLabel(t("About"))
        DxTextField(
            draft.bio,
            { text -> vm.update { it.copy(bio = text.take(280)) } },
            Modifier.heightIn(min = 80.dp),
            placeholder = t("Bio (optional)"),
            singleLine = false,
            minLines = 3,
        )
    }
    if (vm.ownsGuild || vm.operator) {
        GroupedList(dividerInset = 47.dp) {
            if (vm.ownsGuild) {
                SwitchRow(
                    t("Show a crown on guilds I own"),
                    draft.showCrown,
                    { on -> vm.update { it.copy(showCrown = on) } },
                    icon = DxIcons.Crown,
                )
            }
            if (vm.operator) {
                SwitchRow(
                    t("Show that I run this server"),
                    draft.showOperator,
                    { on -> vm.update { it.copy(showOperator = on) } },
                    icon = DxIcons.Server,
                )
            }
        }
    }
    Text(t(IMAGE_HELP), color = colors.textDim, fontSize = 11.5.sp, lineHeight = 16.sp)
}
