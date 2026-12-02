package com.discordia.app.ui.voice

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.InvitePeer

/** `INVITE_LIFETIME_SECS`: an invite and its chat row last a day. */
const val INVITE_LIFETIME_MILLIS = 24L * 60 * 60 * 1000

enum class InviteCardState { Join, Connected, Expired }

/** `VoiceInviteCardRow`: Connected while I am in that channel; an expired row is not drawn at all. */
fun inviteCardState(channelId: String, myVoiceChannel: String?, expiresAtMillis: Long?, nowMillis: Long): InviteCardState = when {
    expiresAtMillis != null && nowMillis >= expiresAtMillis -> InviteCardState.Expired
    myVoiceChannel == channelId -> InviteCardState.Connected
    else -> InviteCardState.Join
}

/** `recipients`' search and order: by name ignoring case, then by key. */
fun invitePeers(peers: List<InvitePeer>, query: String): List<InvitePeer> {
    val needle = query.trim().lowercase()
    return peers
        .filter { needle.isEmpty() || needle in it.name.lowercase() || needle in it.pubkey }
        .sortedWith(compareBy<InvitePeer> { it.name.lowercase() }.thenBy { it.pubkey })
}

/** `invitation` is None for someone outside the guild until the address and the code are both known. */
fun canSendInvite(peer: InvitePeer, addressKnown: Boolean, codeKnown: Boolean): Boolean =
    peer.member || (addressKnown && codeKnown)

/** The note above the footer about reaching people outside the guild. */
fun inviteNotice(addressKnown: Boolean, codeKnown: Boolean, canCreateInvite: Boolean): StringKey? = when {
    !addressKnown -> StringKey("A public server address is needed to invite people outside this community.")
    !codeKnown && canCreateInvite -> StringKey("Fetching the invite code…")
    else -> null
}
