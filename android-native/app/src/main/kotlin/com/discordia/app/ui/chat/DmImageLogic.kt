package com.discordia.app.ui.chat

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.DmImage
import com.discordia.app.model.DmImageStatus

/** What a status line says: a catalog key, or the core's own English error (`I18n.message`). */
sealed interface DmImageText {
    data class Key(val key: StringKey) : DmImageText
    data class Error(val message: String) : DmImageText
}

private fun failure(image: DmImage): DmImageText = DmImageText.Error(image.error.orEmpty())

/** `EncryptedImage` before it is ready: the box's line, its one action, and whether it shimmers. */
data class EncryptedLook(val text: DmImageText?, val action: StringKey?, val cancel: Boolean, val skeleton: Boolean, val spinner: Boolean)

fun encryptedLook(image: DmImage): EncryptedLook {
    val text = when (image.status) {
        DmImageStatus.Uploading -> DmImageText.Key(StringKey(if (image.fileBytes == null) "Uploading encrypted image…" else "Uploading encrypted file…"))
        DmImageStatus.Loading -> DmImageText.Key(StringKey("Loading encrypted image…"))
        DmImageStatus.Waiting -> DmImageText.Key(StringKey("Encrypted image — accept this conversation to load it."))
        DmImageStatus.Evicted -> DmImageText.Key(StringKey("Image ready to load."))
        DmImageStatus.Failed, DmImageStatus.UploadFailed -> failure(image)
        DmImageStatus.Ready -> null
    }
    val action = when (image.status) {
        DmImageStatus.Evicted -> StringKey("Load image")
        DmImageStatus.Failed, DmImageStatus.UploadFailed -> StringKey("Retry")
        else -> null
    }
    val uploading = image.status == DmImageStatus.Uploading
    return EncryptedLook(text, action, cancel = image.upload, skeleton = uploading || image.status == DmImageStatus.Loading, spinner = uploading)
}

/** How a press on the encrypted box's action is carried out: an upload is sent again, a download fetched again. */
fun retriesUpload(image: DmImage): Boolean = image.upload

/**
 * `ViewOnce`. Mine shows how it is going out and never opens; theirs is one button that opens only
 * once accepted, and while one open is underway it cannot start another.
 */
sealed interface ViewOnceLook {
    data class Mine(val text: DmImageText, val spinner: Boolean, val retry: Boolean, val cancel: Boolean) : ViewOnceLook
    data class Theirs(val text: StringKey, val enabled: Boolean, val spinner: Boolean) : ViewOnceLook
}

fun viewOnceLook(image: DmImage, opening: Boolean): ViewOnceLook {
    if (image.mine) {
        val text = when (image.status) {
            DmImageStatus.Uploading -> DmImageText.Key(StringKey("Sending a view-once picture…"))
            DmImageStatus.UploadFailed, DmImageStatus.Failed -> failure(image)
            else -> DmImageText.Key(StringKey("View-once picture · not opened yet"))
        }
        return ViewOnceLook.Mine(
            text,
            spinner = image.status == DmImageStatus.Uploading,
            retry = image.status == DmImageStatus.UploadFailed,
            cancel = image.upload,
        )
    }
    val text = when {
        opening -> StringKey("Opening…")
        image.accepted -> StringKey("View-once picture · press to open")
        else -> StringKey("View-once picture — accept this conversation to open it.")
    }
    return ViewOnceLook.Theirs(text, enabled = !opening && image.accepted, spinner = opening)
}

/**
 * One view-once open: a press starts it unless one is running; it ends with the picture shown and
 * the message deleted (the core's part), or with the error and the button back.
 */
data class ViewOnceOpen(val opening: Set<String> = emptySet()) {
    fun start(messageId: String): ViewOnceOpen? = if (messageId in opening) null else ViewOnceOpen(opening + messageId)
    fun finish(messageId: String): ViewOnceOpen = ViewOnceOpen(opening - messageId)
}
