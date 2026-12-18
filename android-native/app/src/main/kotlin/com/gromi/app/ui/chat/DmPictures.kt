package com.gromi.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.gromi.app.i18n.LocalI18n
import com.gromi.app.i18n.t
import com.gromi.app.media.PictureSource
import com.gromi.app.model.CallOutcome
import com.gromi.app.model.DmImage
import com.gromi.app.model.DmImageStatus
import com.gromi.app.model.MessageRow
import com.gromi.app.theme.Gromi
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.Picture
import com.gromi.app.ui.components.TouchTarget
import com.gromi.app.ui.social.callLabel
import com.gromi.app.ui.social.clockTime
import com.gromi.app.ui.social.offersCallBack
import java.time.ZoneId

/** An encrypted DM picture, either kind; its file name under it, as `EncryptedImageDetails` adds. */
@Composable
fun DmPicture(row: MessageRow, image: DmImage, actions: RowActions) {
    if (image.viewOnce) {
        ViewOnce(row, image, actions)
        return
    }
    // A picture loads only while its row is on screen, and the core drops it once none is.
    DisposableEffect(row.id) {
        actions.onDmImageWatch(row.id, true)
        onDispose { actions.onDmImageWatch(row.id, false) }
    }
    if (image.status == DmImageStatus.Ready) {
        val source = remember(row.id) { PictureSource.DmImage(row.id) }
        val ratio = ratioOf(image)
        val shape = RoundedCornerShape(8.dp)
        Picture(
            source,
            t("attachment"),
            Modifier
                .padding(top = 4.dp)
                .widthIn(max = 400.dp)
                .heightIn(max = 300.dp)
                .then(if (ratio != null) Modifier.aspectRatio(ratio, matchHeightConstraintsFirst = ratio < 1f) else Modifier.size(200.dp))
                .clip(shape)
                .border(1.dp, Gromi.colors.border, shape)
                .clickable(role = Role.Image) { actions.onDmImage(row) },
            contentScale = ContentScale.Fit,
        )
    } else {
        EncryptedBox(row, image, actions)
    }
    image.pendingCaption?.let { Text(it, color = Gromi.colors.text.copy(alpha = 0.6f), fontSize = 14.sp, modifier = Modifier.padding(top = 4.dp)) }
    image.name?.let { Text(it, color = Gromi.colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp).widthIn(max = 320.dp)) }
}

private fun ratioOf(image: DmImage): Float? {
    val w = image.width ?: return null
    val h = image.height ?: return null
    return if (w > 0 && h > 0) w.toFloat() / h else null
}

@Composable
private fun DmImageText.render(): String = when (this) {
    is DmImageText.Key -> LocalI18n.current.t(key)
    is DmImageText.Error -> LocalI18n.current.message(message)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun EncryptedBox(row: MessageRow, image: DmImage, actions: RowActions) {
    val colors = Gromi.colors
    val look = encryptedLook(image)
    val shape = RoundedCornerShape(8.dp)
    val ratio = ratioOf(image).takeIf { look.action == null && !look.cancel }
    FlowRow(
        Modifier
            .padding(top = 4.dp)
            .widthIn(min = 120.dp, max = 400.dp)
            .heightIn(min = 48.dp, max = 300.dp)
            .then(if (ratio != null) Modifier.aspectRatio(ratio, matchHeightConstraintsFirst = ratio < 1f) else Modifier)
            .clip(shape)
            .background(if (look.skeleton) colors.bg2 else colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
        verticalArrangement = Arrangement.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (look.spinner) Spinner()
            look.text?.let { Text(it.render(), color = colors.textMuted, fontSize = 12.sp, textAlign = TextAlign.Center) }
        }
        look.action?.let { action ->
            TextButton(LocalI18n.current.t(action)) { if (retriesUpload(image)) actions.onRetry(row) else actions.onDmImageAction(row) }
        }
        if (look.cancel) TextButton(t("Cancel"), muted = true) { actions.onDmImageCancel(row) }
    }
}

@Composable
private fun Spinner() {
    CircularProgressIndicator(
        color = Gromi.colors.accentStrong,
        strokeWidth = 2.dp,
        modifier = Modifier.padding(end = 6.dp).size(12.dp),
    )
}

@Composable
private fun TextButton(label: String, muted: Boolean = false, onClick: () -> Unit) {
    val colors = Gromi.colors
    Box(
        Modifier
            .sizeIn(minHeight = TouchTarget)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = if (muted) colors.textMuted else colors.accent, fontSize = 12.sp)
    }
}

/** `ViewOnce`: never loads into the cache; opening it shows it once and deletes the message. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ViewOnce(row: MessageRow, image: DmImage, actions: RowActions) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(8.dp)
    when (val look = viewOnceLook(image, actions.viewOnceOpening(row.id))) {
        is ViewOnceLook.Mine -> FlowRow(
            Modifier
                .padding(top = 4.dp)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, colors.border, shape)
                .padding(horizontal = 12.dp),
            verticalArrangement = Arrangement.Center,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(Modifier.heightIn(min = 36.dp), verticalAlignment = Alignment.CenterVertically) {
                if (look.spinner) Spinner()
                Text(look.text.render(), color = colors.textMuted, fontSize = 12.sp)
            }
            if (look.retry) TextButton(t("Retry")) { actions.onRetry(row) }
            if (look.cancel) TextButton(t("Cancel")) { actions.onDmImageCancel(row) }
        }
        is ViewOnceLook.Theirs -> Row(
            Modifier
                .padding(top = 4.dp)
                .heightIn(min = TouchTarget)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, if (look.enabled) colors.accent else colors.border, shape)
                .clickable(enabled = look.enabled, role = Role.Button) { actions.onViewOnce(row) }
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (look.spinner) Spinner()
            Text(LocalI18n.current.t(look.text), color = if (look.enabled) colors.accent else colors.textMuted, fontSize = 12.sp)
        }
    }
}

/** `CallHistoryRow`: a call drawn in place of the message, with a redial unless it is still ringing. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CallHistoryRow(row: MessageRow, zone: ZoneId, actions: RowActions) {
    val record = row.call ?: return
    val colors = Gromi.colors
    val tint = if (record.outcome == CallOutcome.Missed) colors.danger else colors.textMuted
    val shape = RoundedCornerShape(10.dp)
    FlowRow(
        Modifier
            .padding(horizontal = 16.dp, vertical = 8.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.bg2)
            .border(1.dp, colors.border, shape)
            .padding(12.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.Center,
    ) {
        Row(Modifier.weight(1f).heightIn(min = TouchTarget), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Icon(DxIcons.Phone, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
            Text(LocalI18n.current.t(callLabel(record)), color = tint, fontSize = 13.sp, modifier = Modifier.weight(1f))
            Text(clockTime(row.createdAtMillis, zone), color = colors.textDim, fontSize = 11.sp)
        }
        if (offersCallBack(record)) Column { actions.callBack() }
    }
}
