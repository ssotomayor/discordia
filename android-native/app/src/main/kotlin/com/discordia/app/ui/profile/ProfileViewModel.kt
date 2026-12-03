package com.discordia.app.ui.profile

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.CropShape
import com.discordia.app.model.CroppedImage
import com.discordia.app.model.ProfileDraft
import com.discordia.app.model.ProfileEditing
import com.discordia.app.ui.chat.IMAGE_EXTENSIONS
import com.discordia.app.ui.components.discardPicked
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** A picture waiting in the crop editor, for the avatar or the banner. */
data class Cropping(val path: String, val shape: CropShape)

/**
 * `ProfileEditor`'s state: the open dialog's fields, kept across recreation, and the picture being
 * cropped. Pick generations mean a slow pick that returns after another began is dropped.
 */
class ProfileViewModel(val core: Core, private val platform: Platform, private val saved: SavedStateHandle) : ViewModel() {

    var draft by mutableStateOf(restore())
        private set
    var canRename by mutableStateOf(saved[RENAME] ?: false)
        private set
    var ownsGuild by mutableStateOf(saved[OWNS] ?: false)
        private set
    var operator by mutableStateOf(saved[OPERATOR] ?: false)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var cropping by mutableStateOf(restoreCrop())
        private set
    private var generation = 0

    /** `load_current`, then open. */
    fun open() {
        viewModelScope.launch { core.profileEditing()?.let(::opened) }
    }

    private fun opened(editing: ProfileEditing) {
        canRename = editing.canRename
        ownsGuild = editing.ownsGuild
        operator = editing.operator
        saved[RENAME] = canRename
        saved[OWNS] = ownsGuild
        saved[OPERATOR] = operator
        resetImages()
        error = null
        edit(editing.draft)
    }

    fun close() {
        resetImages()
        edit(null)
    }

    fun edit(next: ProfileDraft?) {
        draft = next
        saved[DRAFT] = next?.let {
            arrayListOf(it.name, it.avatar.orEmpty(), it.banner.orEmpty(), it.bio, it.status, it.customStatus, it.showCrown.toString(), it.showOperator.toString())
        }
    }

    fun update(change: (ProfileDraft) -> ProfileDraft) {
        draft?.let { edit(change(it)) }
    }

    fun pick(shape: CropShape) {
        val request = ++generation
        viewModelScope.launch {
            val path = try {
                platform.pickDocument(IMAGE_EXTENSIONS)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                if (request == generation) error = failure.message
                null
            } ?: return@launch
            if (request != generation || draft == null) {
                withContext(Dispatchers.IO) { discardPicked(path) }
                return@launch
            }
            cropping?.let { discard(it.path) }
            storeCrop(Cropping(path, shape))
        }
    }

    /** `embed_image`: past 2 MiB once cropped the picture is dropped, with the size said. */
    fun cropped(image: CroppedImage) {
        val shape = cropping?.shape ?: return
        resetImages()
        val kept = image.path.takeIf { image.bytes <= MAX_IMAGE_BYTES }
        error = if (kept == null) {
            "This image is ${image.bytes} bytes after cropping — the limit is 2 MiB (2,097,152 bytes)."
        } else {
            null
        }
        update { if (shape == CropShape.Banner) it.copy(banner = kept) else it.copy(avatar = kept) }
    }

    /** `reset_images`: any pick in flight is forgotten. */
    fun resetImages() {
        generation++
        cropping?.let { discard(it.path) }
        storeCrop(null)
    }

    fun save() {
        val current = draft ?: return
        if (canRename && current.name.isBlank()) return
        viewModelScope.launch {
            core.saveProfile(current)
                .onSuccess { close() }
                .onFailure { error = it.message }
        }
    }

    private fun discard(path: String) {
        viewModelScope.launch(Dispatchers.IO) { discardPicked(path) }
    }

    private fun storeCrop(next: Cropping?) {
        cropping = next
        saved[CROP] = next?.let { arrayListOf(it.path, it.shape.name) }
    }

    private fun restore(): ProfileDraft? {
        val fields = saved.get<ArrayList<String>>(DRAFT) ?: return null
        if (fields.size != 8) return null
        return ProfileDraft(
            name = fields[0],
            avatar = fields[1].ifEmpty { null },
            banner = fields[2].ifEmpty { null },
            bio = fields[3],
            status = fields[4],
            customStatus = fields[5],
            showCrown = fields[6].toBoolean(),
            showOperator = fields[7].toBoolean(),
        )
    }

    private fun restoreCrop(): Cropping? {
        val fields = saved.get<ArrayList<String>>(CROP) ?: return null
        val shape = CropShape.entries.firstOrNull { it.name == fields.getOrNull(1) } ?: return null
        return Cropping(fields[0], shape)
    }

    private companion object {
        const val DRAFT = "profile.draft"
        const val CROP = "profile.crop"
        const val RENAME = "profile.rename"
        const val OWNS = "profile.owns"
        const val OPERATOR = "profile.operator"
    }
}
