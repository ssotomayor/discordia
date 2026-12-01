package com.discordia.app.ui.chat

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.MessageRow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** `state::ReplyDraft`: the name is a fallback, resolved again from the window while the row is held (trap 8). */
data class ReplyDraft(
    val channelId: String,
    val messageId: String,
    val authorPubkey: String,
    val authorName: String,
    val excerpt: String,
)

data class EditDraft(val channelId: String, val messageId: String, val text: String)

/**
 * The chat page's own state: the draft, the reply and edit targets, which survive process death,
 * and where each conversation was left, which lasts the session as `SCROLL_JS` keeps it.
 */
class ChatViewModel(
    private val core: Core,
    private val platform: Platform,
    private val saved: SavedStateHandle,
) : ViewModel() {

    val window: StateFlow<ChatWindow?> = core.chat

    /** The composer is one per channel (`Composer` is keyed by it), so its draft is too. */
    var draft by mutableStateOf(
        TextFieldValue(
            saved.get<String>(DRAFT) ?: "",
            TextRange(saved.get<Int>(DRAFT_START) ?: 0, saved.get<Int>(DRAFT_END) ?: 0),
        ),
    )
        private set
    private var draftChannel: String? = saved.get<String>(DRAFT_CHANNEL)

    var reply by mutableStateOf(restoreReply())
        private set
    var editing by mutableStateOf(restoreEdit())
        private set

    /** The toast `submit` raises when the draft is kept. */
    var sendError by mutableStateOf<String?>(null)
        private set

    /** Raised by a swipe: the composer takes focus, which opens the keyboard. */
    var focusRequests by mutableIntStateOf(0)
        private set

    /** Raised by a send: `follow_bottom`, whoever sends is taken to the bottom to see it. */
    var followRequests by mutableIntStateOf(0)
        private set

    private val anchors = HashMap<String, ScrollAnchor>()
    private var lastTyping: Long? = null
    private var sending = false

    /** A conversation opened: the last one's composer and editor went with it. */
    fun open(channelId: String) {
        if (draftChannel == channelId) return
        draftChannel = channelId
        saved[DRAFT_CHANNEL] = channelId
        storeDraft(TextFieldValue())
        sendError = null
        lastTyping = null
        if (editing?.channelId != channelId) storeEdit(null)
    }

    fun onDraftChange(channelId: String, value: TextFieldValue, chipCodes: Set<String>) {
        val next = deleteWholeChip(draft, value, chipCodes)
        val changed = next.text != draft.text
        storeDraft(next)
        if (changed) sendError = null
        if (changed && next.text.isNotEmpty()) {
            val now = System.currentTimeMillis()
            if (shouldSendTyping(lastTyping, now)) {
                lastTyping = now
                core.setTyping(channelId)
            }
        }
    }

    // One send at a time: a second tap while the core answers would send the draft twice.
    fun submit(channelId: String) {
        val text = draft.text.trim()
        if (text.isEmpty() || sending) return
        val replyTo = reply?.takeIf { it.channelId == channelId }
        sending = true
        viewModelScope.launch {
            try {
                core.send(channelId, text, replyTo?.messageId)
                    .onSuccess {
                        if (draft.text.trim() == text) storeDraft(TextFieldValue())
                        if (replyTo != null && reply == replyTo) storeReply(null)
                        followRequests++
                    }
                    .onFailure { sendError = it.message ?: it.toString() }
            } finally {
                sending = false
            }
        }
    }

    fun pick(suggestion: Suggestion) {
        storeDraft(insertAt(draft, pickText(suggestion, space = true), replaceToken = true))
        recentKey(suggestion)?.let(core::noteEmojiUsed)
    }

    fun format(format: Format) = storeDraft(wrapSelection(draft, format))

    fun startReply(row: MessageRow) =
        storeReply(ReplyDraft(row.channelId, row.id, row.authorPubkey, row.authorName, row.replyExcerpt))

    /** `swipe-reply.js` focuses inside the gesture, where Android still lets focus raise the keyboard. */
    fun swipeReply(row: MessageRow) {
        startReply(row)
        focusRequests++
    }

    fun cancelReply() = storeReply(null)

    fun startEdit(row: MessageRow) = storeEdit(EditDraft(row.channelId, row.id, row.content))

    fun onEditChange(text: String) {
        editing?.let { storeEdit(it.copy(text = text)) }
    }

    fun cancelEdit() = storeEdit(null)

    fun saveEdit(row: MessageRow) {
        val edit = editing?.takeIf { it.messageId == row.id } ?: return
        when (val outcome = editOutcome(edit.text, row.content, row.image != null || row.attachment != null)) {
            EditOutcome.Cancel -> storeEdit(null)
            EditOutcome.Keep -> Unit
            is EditOutcome.Save -> {
                core.edit(row.channelId, row.id, outcome.text)
                storeEdit(null)
            }
        }
    }

    fun toggleReaction(row: MessageRow, emoji: String) = core.react(row.channelId, row.id, emoji)

    /** `react_picked`: a pick from the strip or the picker also counts as a recent use. */
    fun reactPicked(row: MessageRow, emoji: String) {
        core.noteEmojiUsed(emoji)
        core.react(row.channelId, row.id, emoji)
    }

    fun delete(row: MessageRow) = core.delete(row.channelId, row.id)
    fun pin(row: MessageRow) = core.pin(row.channelId, row.id, !row.pinned)
    fun bookmark(row: MessageRow) = core.toggleBookmark(row.channelId, row.id)
    fun retry(row: MessageRow) = core.retry(row.id)
    fun copy(row: MessageRow) = platform.copyText(row.content)
    fun openLink(url: String) = platform.openExternal(url)
    fun loadOlder(channelId: String) = core.loadOlder(channelId)
    fun markRead(channelId: String) = core.markRead(channelId)
    fun mentionCandidates(channelId: String) = core.mentionCandidates(channelId)
    fun unicodeEmoji() = core.unicodeEmoji()

    fun keep(channelId: String, anchor: ScrollAnchor?) {
        if (anchor == null) anchors.remove(channelId) else anchors[channelId] = anchor
    }

    fun kept(channelId: String): ScrollAnchor? = anchors[channelId]

    private fun storeDraft(value: TextFieldValue) {
        draft = value
        saved[DRAFT] = value.text
        saved[DRAFT_START] = value.selection.start
        saved[DRAFT_END] = value.selection.end
    }

    private fun storeReply(value: ReplyDraft?) {
        reply = value
        saved[REPLY] = value?.let { arrayListOf(it.channelId, it.messageId, it.authorPubkey, it.authorName, it.excerpt) }
    }

    private fun restoreReply(): ReplyDraft? =
        saved.get<ArrayList<String>>(REPLY)?.takeIf { it.size == 5 }?.let { ReplyDraft(it[0], it[1], it[2], it[3], it[4]) }

    private fun storeEdit(value: EditDraft?) {
        editing = value
        saved[EDIT] = value?.let { arrayListOf(it.channelId, it.messageId, it.text) }
    }

    private fun restoreEdit(): EditDraft? =
        saved.get<ArrayList<String>>(EDIT)?.takeIf { it.size == 3 }?.let { EditDraft(it[0], it[1], it[2]) }

    private companion object {
        const val DRAFT = "draft"
        const val DRAFT_START = "draftStart"
        const val DRAFT_END = "draftEnd"
        const val DRAFT_CHANNEL = "draftChannel"
        const val REPLY = "reply"
        const val EDIT = "edit"
    }
}
