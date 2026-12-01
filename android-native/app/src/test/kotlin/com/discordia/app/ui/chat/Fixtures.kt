package com.discordia.app.ui.chat

import com.discordia.app.model.MessageRow
import com.discordia.app.model.Node
import com.discordia.app.model.ReplyPreview

fun rowOf(
    id: String,
    author: String = "a",
    at: Long = 0,
    content: String = "text $id",
    reply: ReplyPreview? = null,
    canEdit: Boolean = false,
    canDelete: Boolean = false,
    canPin: Boolean = false,
    canBookmark: Boolean = false,
) = MessageRow(
    id = id,
    channelId = "c",
    authorPubkey = author,
    authorName = author,
    nameColor = 0xFFFFFFFF,
    rank = null,
    bot = false,
    createdAtMillis = at,
    editedAtMillis = null,
    content = content,
    nodes = listOf(Node.Text(content)),
    markdown = false,
    jumbo = false,
    spacedMentions = emptyList(),
    mentionsMe = false,
    replyExcerpt = content,
    reply = reply,
    reactions = emptyList(),
    image = null,
    attachment = null,
    card = null,
    pinned = false,
    delivery = null,
    editPending = false,
    expiresAtMillis = null,
    canEdit = canEdit,
    canDelete = canDelete,
    canPin = canPin,
    canBookmark = canBookmark,
    bookmarked = false,
)
