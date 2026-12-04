package com.discordia.app.ui.guild

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.CropShape
import com.discordia.app.model.DraftState
import com.discordia.app.model.FileLimits
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.MemberSort
import com.discordia.app.model.Permission
import com.discordia.app.model.RoleRow
import com.discordia.app.model.SoundUpload
import com.discordia.app.model.StagedSound
import com.discordia.app.ui.chat.IMAGE_EXTENSIONS
import com.discordia.app.ui.chat.STORED_IMAGE_EXTENSIONS
import com.discordia.app.ui.components.discardPicked
import com.discordia.app.ui.tools.FileLimitValues
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What floats over the sheet: the crop editor, an emoji picker or a colour palette, and for which field. */
sealed interface SheetPicker {
    data class Crop(val path: String, val shape: CropShape) : SheetPicker
    data class TierEmoji(val index: Int) : SheetPicker
    data class TierColor(val index: Int) : SheetPicker
    data object RoleColor : SheetPicker
    data class StagedEmoji(val key: Long) : SheetPicker
    data class SoundEmoji(val soundId: String) : SheetPicker
}

/** A staged sound's name and emoji as typed, held here because Add sends them. */
data class StagedEdit(val name: String, val emoji: String?)

/**
 * Guild settings' drafts and pickers, kept across Activity recreation. [open] starts afresh, as the
 * dialog's mount did; [attach] only resumes, so a recreated sheet keeps every unsaved edit.
 */
class GuildSettingsViewModel(
    val core: Core,
    private val platform: Platform,
    private val saved: SavedStateHandle,
) : ViewModel() {

    var guildId by mutableStateOf(saved.get<String>(GUILD))
        private set
    /** The section's page on screen; null is the index. */
    var tab by mutableStateOf(saved.get<String>(TAB)?.let { name -> GuildTab.entries.firstOrNull { it.name == name } })
        private set
    var draft by mutableStateOf(saved.get<ArrayList<String>>(DRAFT)?.let(DraftCodec::decode))
        private set
    var settings by mutableStateOf<GuildSettings?>(null)
        private set
    var changes by mutableStateOf(DraftState())
        private set

    /** "Saved." until the next edit. */
    var savedNote by mutableStateOf(saved.get<Boolean>(SAVED) == true)
        private set
    var failure by mutableStateOf<String?>(null)
        private set
    var saving by mutableStateOf(false)
        private set

    // Files & retention: the upload limits are not the draft's; the one Save sends them by their own call.
    var fileLimits by mutableStateOf<FileLimits?>(null)
        private set
    private val restoredLimits = unpackLimits(saved.get<ArrayList<String>>(LIMITS))
    private var limitsStored by mutableStateOf(restoredLimits?.first)
    var limitsForm by mutableStateOf(restoredLimits?.second)
    private var limitsRestored = restoredLimits?.let { FilesForm.of(it.first) != it.second } == true
        private set

    /** The limits typed are no numbers, or past this server's ceilings: nothing was sent. */
    var limitsInvalid by mutableStateOf(false)
        private set

    /** The core's refusal of the limits, in its English. */
    var limitsFailure by mutableStateOf<String?>(null)
        private set
    private var limitsAsked by mutableStateOf(false)

    /** Manage Guild, as the old dialog was gated, and only once the guild's own limits were asked for. */
    val canEditLimits: Boolean get() = limitsAsked && fileLimits?.canEdit == true

    val limitsDirty: Boolean
        get() {
            val form = limitsForm ?: return false
            return canEditLimits && filesFormValues(form) != limitsStored
        }

    /** Whether Save has anything to send. */
    val dirty: Boolean get() = changes.dirty || limitsDirty

    /** The pages holding an edit not saved yet. */
    val unsaved: List<GuildTab> get() = unsavedPages(changes.unsaved, limitsDirty)

    /** How many settings moved, as far as the drafts themselves show; zero when only the core can tell. */
    val changeCount: Int
        get() {
            val drafted = settings?.draft?.let { stored -> draft?.let { countChanges(stored, it) } } ?: 0
            val limits = limitsStored?.takeIf { limitsDirty }?.let { stored -> limitsForm?.let { countLimitChanges(stored, it) } } ?: 0
            return drafted + limits
        }

    /** A picture pick that went wrong before the crop editor (`upload_note`). */
    var pictureNote by mutableStateOf<String?>(null)
        private set
    var picker by mutableStateOf(restorePicker())
        private set

    /** The role's own page is up, over the list. */
    var roleOpen by mutableStateOf(saved.get<Boolean>(ROLE_OPEN) == true)
        private set

    // The role page's form: the role being edited, or a new one.
    var editingRole by mutableStateOf(saved.get<String>(ROLE_ID))
        private set
    var roleName by mutableStateOf(saved.get<String>(ROLE_NAME).orEmpty())
        private set
    var roleColor by mutableStateOf(saved.get<String>(ROLE_COLOR))
        private set
    var rolePermissions by mutableStateOf(saved.get<ArrayList<String>>(ROLE_PERMISSIONS).orEmpty().mapNotNull { name -> Permission.entries.firstOrNull { it.name == name } })
        private set

    // The Emoji tab: the picked picture waiting for a name.
    var emojiPick by mutableStateOf(saved.get<String>(EMOJI_PICK))
        private set
    var emojiError by mutableStateOf<String?>(null)
        private set

    // The Soundboard tab.
    var staged by mutableStateOf<List<StagedSound>>(emptyList())
        private set
    var stagedEdits by mutableStateOf(restoreEdits())
        private set
    var checking by mutableIntStateOf(0)
        private set
    var adding by mutableStateOf(false)
        private set
    var soundError by mutableStateOf<String?>(null)
        private set

    private var attached: String? = null
    private var watchers: List<Job> = emptyList()
    private var changesJob: Job? = null
    private var echoFrom: Triple<String, String?, String?>? = null

    /** Opening on [openOn], or on the index: nothing from a sheet shown before carries over. */
    fun open(guildId: String, openOn: GuildTab?) {
        detach()
        dropPicked()
        this.guildId = guildId
        saved[GUILD] = guildId
        showTab(openOn)
        storeDraft(null)
        storeLimits(null, null)
        fileLimits = null
        storeSaved(false)
        failure = null
        saving = false
        pictureNote = null
        newRole()
        showRole(false)
        storeEmojiPick(null)
        emojiError = null
        storeEdits(emptyMap())
        soundError = null
        adding = false
        echoFrom = null
    }

    /** The sheet is on screen for [guildId]: the core is asked once, then watched. */
    fun attach(guildId: String) {
        if (attached == guildId) return
        if (this.guildId != guildId) open(guildId, null)
        attached = guildId
        core.openGuildSettings(guildId)
        watchers = listOf(
            viewModelScope.launch { core.guildSettings(guildId).collect { onSettings(it) } },
            viewModelScope.launch { core.fileLimits(guildId).collect { onLimits(it) } },
            viewModelScope.launch {
                core.stagedSounds(guildId).collect { list ->
                    staged = list
                    if (list.isEmpty()) adding = false
                    val keys = list.mapTo(HashSet()) { it.key }
                    if (stagedEdits.keys.any { it !in keys }) storeEdits(stagedEdits.filterKeys { it in keys })
                }
            },
        )
    }

    /** Unsaved drafts go, as the dialog's did. */
    fun close() {
        limitsRestored = false
        detach()
        dropPicked()
        guildId = null
        saved[GUILD] = null
        storeDraft(null)
        storeLimits(null, null)
        storeEmojiPick(null)
    }

    private fun detach() {
        watchers.forEach { it.cancel() }
        watchers = emptyList()
        changesJob?.cancel()
        attached = null
        settings = null
        changes = DraftState()
        fileLimits = null
        limitsAsked = false
    }

    private fun onSettings(next: GuildSettings?) {
        settings = next
        if (next == null) return
        askLimits(next)
        val current = draft
        val echo = echoFrom
        when {
            current == null -> storeDraft(next.draft)
            // What was saved comes back as the core stores it; adopting it is what stops the form reading dirty.
            echo != null && echo != Triple(next.draft.name, next.draft.icon, next.draft.banner) -> {
                echoFrom = null
                storeDraft(current.copy(icon = next.draft.icon, banner = next.draft.banner))
            }
            else -> refreshChanges()
        }
    }

    /** The core's only ask for a guild's file policy goes by one of its channels. */
    private fun askLimits(settings: GuildSettings) {
        if (limitsAsked || !settings.can.manage) return
        val channel = core.channels.value.firstOrNull { it.guildId == settings.guildId }?.id
            ?: settings.earningChannels.firstOrNull()?.channelId
            ?: return
        core.openChatTools(channel)
        limitsAsked = true
    }

    /** The form is refilled whenever what is stored changes, as the old dialog's was. */
    private fun onLimits(next: FileLimits?) {
        fileLimits = next
        if (next == null) return
        val stored = storedValues(next)
        // Edits restored after process death wait for the policy they were made against: the default comes first.
        if (limitsRestored) {
            if (limitsStored == stored) limitsRestored = false
            return
        }
        if (limitsForm == null || limitsStored != stored) storeLimits(stored, FilesForm.of(stored))
    }

    fun editLimits(next: FilesForm) {
        val stored = limitsStored ?: return
        storeSaved(false)
        failure = null
        storeLimits(stored, next)
    }

    fun showTab(next: GuildTab?) {
        tab = next
        saved[TAB] = next?.name
    }

    fun edit(change: (GuildSettingsDraft) -> GuildSettingsDraft) {
        val current = draft ?: return
        storeSaved(false)
        failure = null
        storeDraft(change(current))
    }

    /** The one Save: the limits by their own call, then the draft; a limit this app can tell is out of range sends neither. */
    fun save() {
        val id = guildId ?: return
        val current = draft ?: return
        val drafted = changes.dirty || current != settings?.draft
        if (drafted && changes.nameEmpty) {
            failure = NAME_NEEDED
            return
        }
        val limits = limitsForm?.takeIf { limitsDirty }?.let { form ->
            val values = filesFormValues(form)?.takeIf { typed -> fileLimits?.let { withinCeilings(typed, it) } == true }
            if (values == null) {
                limitsInvalid = true
                // The refusal is drawn beside the fields; from any other page the Save would look dead.
                showTab(GuildTab.Files)
                return
            }
            values
        }
        failure = null
        limitsFailure = null
        val before = settings?.draft
        // Armed before the call: the echo can arrive before the call returns.
        echoFrom = before?.takeIf { drafted && changes.unsaved.contains(GuildTab.Overview) }?.let { Triple(it.name, it.icon, it.banner) }
        saving = true
        viewModelScope.launch {
            var done = true
            if (limits != null) {
                core.setFileLimits(id, limits.filesKb, limits.avatarsKb, limits.stickersKb, limits.days).onFailure {
                    done = false
                    limitsFailure = it.message ?: it.toString()
                    showTab(GuildTab.Files)
                }
            }
            if (drafted) {
                core.saveGuildSettings(id, current).onFailure {
                    done = false
                    echoFrom = null
                    failure = it.message
                }
            }
            if (done) storeSaved(true)
            saving = false
        }
    }

    /** Discard: every draft goes back to what is saved, and the sheet stays open. */
    fun discard() {
        val stored = settings?.draft ?: return
        limitsRestored = false
        failure = null
        storeSaved(false)
        limitsStored?.let { storeLimits(it, FilesForm.of(it)) }
        storeDraft(stored)
    }

    /** The member order applies at once; the draft follows, or Save would send the old order back. */
    fun setMemberSort(sort: MemberSort) {
        val id = guildId ?: return
        core.setMemberSort(id, sort)
        draft?.let { storeDraft(it.copy(leveling = it.leveling.copy(memberSort = sort))) }
    }

    private fun refreshChanges() {
        val id = guildId ?: return
        val current = draft ?: return
        changesJob?.cancel()
        changesJob = viewModelScope.launch { core.guildSettingsChanges(id, current).onSuccess { changes = it } }
    }

    fun copy(text: String): Boolean = platform.copyText(text)

    // Pictures: the icon and banner through the crop editor.

    fun pickPicture(shape: CropShape) {
        viewModelScope.launch {
            val path = pick(IMAGE_EXTENSIONS) { pictureNote = it } ?: return@launch
            dropPicked()
            pictureNote = null
            storePicker(SheetPicker.Crop(path, shape))
        }
    }

    fun cropped(shape: CropShape, value: String) {
        edit { if (shape == CropShape.Banner) it.copy(banner = value) else it.copy(icon = value) }
        closePicker()
    }

    // Pickers over the sheet.

    fun openPicker(next: SheetPicker) {
        dropPicked()
        storePicker(next)
    }

    fun closePicker() {
        dropPicked()
        storePicker(null)
    }

    // Roles: each saves on its own button.

    fun editRole(role: RoleRow) {
        storeRole(role.id, role.name, role.color, role.permissions)
        showRole(true)
    }

    fun openNewRole() {
        newRole()
        showRole(true)
    }

    /** Back from the role's page: what was typed and not saved goes, as picking another role always dropped it. */
    fun closeRole() = showRole(false)

    private fun newRole() = storeRole(null, "", null, emptyList())

    private fun showRole(open: Boolean) {
        roleOpen = open
        saved[ROLE_OPEN] = open
    }

    fun typeRoleName(name: String) = storeRole(editingRole, name, roleColor, rolePermissions)

    fun pickRoleColor(color: String?) {
        storeRole(editingRole, roleName, color, rolePermissions)
        closePicker()
    }

    fun toggleRolePermission(permission: Permission) {
        val next = if (permission in rolePermissions) rolePermissions - permission else rolePermissions + permission
        storeRole(editingRole, roleName, roleColor, next)
    }

    fun saveRole() {
        val id = guildId ?: return
        if (roleName.isBlank()) return
        val role = editingRole
        val name = roleName
        val color = roleColor
        val grants = rolePermissions
        viewModelScope.launch {
            core.saveRole(id, role, name, color, grants).onSuccess {
                newRole()
                closeRole()
            }
        }
    }

    // Emoji.

    fun pickEmoji() {
        viewModelScope.launch {
            val path = pick(STORED_IMAGE_EXTENSIONS) { emojiError = it } ?: return@launch
            val limit = settings?.limits?.emojiBytes ?: Long.MAX_VALUE
            if (withContext(Dispatchers.IO) { File(path).length() } > limit) {
                withContext(Dispatchers.IO) { discardPicked(path) }
                emojiError = "That image is over 256 KB."
                return@launch
            }
            emojiPick?.let(::discard)
            emojiError = null
            storeEmojiPick(path)
        }
    }

    fun addEmoji(shortcode: String, onAdded: () -> Unit) {
        val id = guildId ?: return
        val path = emojiPick ?: run {
            emojiError = "Pick an image first."
            return
        }
        viewModelScope.launch {
            core.addEmoji(id, shortcode, path)
                .onSuccess {
                    discard(path)
                    storeEmojiPick(null)
                    emojiError = null
                    onAdded()
                }
                .onFailure { emojiError = it.message }
        }
    }

    // Sounds: picked one file at a time, each checked as it is staged.

    fun stageSound() {
        val id = guildId ?: return
        viewModelScope.launch {
            val path = pick(AUDIO_EXTENSIONS) { soundError = it } ?: return@launch
            checking++
            val result = core.stageSound(id, path)
            checking--
            discard(path)
            soundError = result.exceptionOrNull()?.message
        }
    }

    fun editStaged(key: Long, edit: StagedEdit) = storeEdits(stagedEdits + (key to edit))

    fun stagedEditOf(sound: StagedSound): StagedEdit = stagedEdits[sound.key] ?: StagedEdit(sound.name, null)

    fun addStaged() {
        val id = guildId ?: return
        val uploads = staged.map { sound -> stagedEditOf(sound).let { SoundUpload(sound.key, it.name, it.emoji) } }
        if (uploads.isEmpty()) return
        adding = true
        soundError = null
        viewModelScope.launch {
            core.addSounds(id, uploads).onFailure {
                adding = false
                soundError = it.message
            }
        }
    }

    fun clearStaged() = staged.forEach { core.discardSound(it.key) }

    private suspend fun pick(extensions: List<String>, onError: (String?) -> Unit): String? = try {
        platform.pickDocument(extensions)
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (error: Exception) {
        onError(error.message)
        null
    }

    private fun dropPicked() {
        (picker as? SheetPicker.Crop)?.let { discard(it.path) }
    }

    private fun discard(path: String) {
        viewModelScope.launch(Dispatchers.IO) { discardPicked(path) }
    }

    override fun onCleared() {
        (picker as? SheetPicker.Crop)?.let { discardPicked(it.path) }
        emojiPick?.let(::discardPicked)
    }

    // Saved state.

    private fun storeDraft(next: GuildSettingsDraft?) {
        draft = next
        saved[DRAFT] = next?.let(DraftCodec::encode)
        refreshChanges()
    }

    private fun storeLimits(stored: FileLimitValues?, form: FilesForm?) {
        limitsStored = stored
        limitsForm = form
        limitsInvalid = false
        limitsFailure = null
        saved[LIMITS] = if (stored != null && form != null) packLimits(stored, form) else null
    }

    private fun storeSaved(on: Boolean) {
        savedNote = on
        saved[SAVED] = on
    }

    private fun storePicker(next: SheetPicker?) {
        picker = next
        saved[PICKER] = when (next) {
            null -> null
            is SheetPicker.Crop -> arrayListOf("crop", next.path, next.shape.name)
            is SheetPicker.TierEmoji -> arrayListOf("tierEmoji", next.index.toString())
            is SheetPicker.TierColor -> arrayListOf("tierColor", next.index.toString())
            SheetPicker.RoleColor -> arrayListOf("roleColor")
            is SheetPicker.StagedEmoji -> arrayListOf("stagedEmoji", next.key.toString())
            is SheetPicker.SoundEmoji -> arrayListOf("soundEmoji", next.soundId)
        }
    }

    private fun restorePicker(): SheetPicker? {
        val parts = saved.get<ArrayList<String>>(PICKER) ?: return null
        val value = parts.getOrNull(1)
        return when (parts.firstOrNull()) {
            "crop" -> CropShape.entries.firstOrNull { it.name == parts.getOrNull(2) }?.let { shape -> value?.let { SheetPicker.Crop(it, shape) } }
            "tierEmoji" -> value?.toIntOrNull()?.let { SheetPicker.TierEmoji(it) }
            "tierColor" -> value?.toIntOrNull()?.let { SheetPicker.TierColor(it) }
            "roleColor" -> SheetPicker.RoleColor
            "stagedEmoji" -> value?.toLongOrNull()?.let { SheetPicker.StagedEmoji(it) }
            "soundEmoji" -> value?.let { SheetPicker.SoundEmoji(it) }
            else -> null
        }
    }

    private fun storeRole(id: String?, name: String, color: String?, permissions: List<Permission>) {
        editingRole = id
        roleName = name
        roleColor = color
        rolePermissions = permissions
        saved[ROLE_ID] = id
        saved[ROLE_NAME] = name
        saved[ROLE_COLOR] = color
        saved[ROLE_PERMISSIONS] = ArrayList(permissions.map { it.name })
    }

    private fun storeEmojiPick(path: String?) {
        emojiPick = path
        saved[EMOJI_PICK] = path
    }

    private fun storeEdits(next: Map<Long, StagedEdit>) {
        stagedEdits = next
        saved[EDITS] = ArrayList(next.flatMap { (key, edit) -> listOf(key.toString(), edit.name, edit.emoji.orEmpty()) })
    }

    private fun restoreEdits(): Map<Long, StagedEdit> {
        val parts = saved.get<ArrayList<String>>(EDITS) ?: return emptyMap()
        return parts.chunked(3).filter { it.size == 3 }.mapNotNull { (key, name, emoji) ->
            key.toLongOrNull()?.let { it to StagedEdit(name, emoji.ifEmpty { null }) }
        }.toMap()
    }

    private companion object {
        const val GUILD = "guildSettings.guild"
        const val TAB = "guildSettings.tab"
        const val DRAFT = "guildSettings.draft"
        const val SAVED = "guildSettings.saved"
        const val PICKER = "guildSettings.picker"
        const val ROLE_OPEN = "guildSettings.roleOpen"
        const val ROLE_ID = "guildSettings.roleId"
        const val ROLE_NAME = "guildSettings.roleName"
        const val ROLE_COLOR = "guildSettings.roleColor"
        const val ROLE_PERMISSIONS = "guildSettings.rolePermissions"
        const val EMOJI_PICK = "guildSettings.emojiPick"
        const val EDITS = "guildSettings.stagedEdits"
        const val LIMITS = "guildSettings.fileLimits"

        /** What the core answers a Save without a name; said here before anything is sent. */
        const val NAME_NEEDED = "A guild needs a name."

        /** The uploader's `accept`: MP3, OGG (and Opus in it) and WAV. */
        val AUDIO_EXTENSIONS = listOf("mp3", "ogg", "oga", "opus", "wav")
    }
}
