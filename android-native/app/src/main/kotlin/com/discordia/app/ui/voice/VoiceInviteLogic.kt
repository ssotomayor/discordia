package com.discordia.app.ui.voice

import com.discordia.app.model.InviteCandidate

/** `recipients`' search and order, which the core applies: by name ignoring case, then by key. */
fun invitePeers(peers: List<InviteCandidate>, query: String): List<InviteCandidate> {
    val needle = query.trim().lowercase()
    return peers
        .filter { needle.isEmpty() || needle in it.name.lowercase() || needle in it.pubkey }
        .sortedWith(compareBy<InviteCandidate> { it.name.lowercase() }.thenBy { it.pubkey })
}
