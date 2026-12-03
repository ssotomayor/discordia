package com.discordia.app.model

import androidx.compose.runtime.Immutable

/** `nostr::call_history::Outcome`, already turned Missed by the core once a ring ran out (trap 18). */
enum class CallOutcome { Started, Missed, Failed, Busy, Declined, Answered }

/** A call-history entry: [outgoing] when I was the caller. */
@Immutable
data class CallRecord(val outcome: CallOutcome, val outgoing: Boolean)

/**
 * A conversation's newest message, for the list: [plain] is `markup::plain` of [content], and
 * [call] is set when the message is a call-history entry. [atMillis] is the corrected time (trap 18).
 */
@Immutable
data class DmLast(
    val atMillis: Long,
    val mine: Boolean,
    val content: String,
    val plain: String,
    val image: Boolean,
    val call: CallRecord? = null,
)

/** Someone in my Nostr contact list, [name] resolved (trap 8). */
@Immutable
data class Contact(val pubkey: String, val name: String, val avatar: String? = null)

/** `nostr::dm_image::Status`. */
enum class DmImageStatus { Uploading, Loading, Waiting, Evicted, Failed, UploadFailed, Ready }

/**
 * An encrypted DM picture (`dm_images`). [error] is set for the two failures; [upload] while it is one of
 * mine still going out; [accepted] when the peer is in my inbox, the only standing that loads.
 */
@Immutable
data class DmImage(
    val viewOnce: Boolean,
    val status: DmImageStatus,
    val mine: Boolean,
    val accepted: Boolean,
    val upload: Boolean = false,
    val error: String? = null,
    val width: Int? = null,
    val height: Int? = null,
    val name: String? = null,
    /** `pending_caption`: the text going out with my picture, drawn dimmed until it has. */
    val pendingCaption: String? = null,
    val fileBytes: Long? = null,
)
