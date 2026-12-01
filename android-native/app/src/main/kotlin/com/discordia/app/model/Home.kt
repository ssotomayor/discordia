package com.discordia.app.model

import androidx.compose.runtime.Immutable

/** `session::SavedSession`, already labelled (`session::label`). */
@Immutable
data class LastSession(val label: String)

/** `protocol::rendezvous::GeoPoint`: self-declared and coarse (trap 25). */
@Immutable
data class GeoPoint(val lat: Double, val lon: Double)

/**
 * `DiscoverEntry` as a row draws it. [direct] is whether the host listed an address of its own
 * (a `transport_addrs` entry that parses as a socket address), else it is reached through the relay.
 */
@Immutable
data class PublicHost(
    val shortcode: String,
    val name: String?,
    val description: String?,
    val idleSecs: Long,
    val direct: Boolean,
    val location: GeoPoint?,
)

/** One rendezvous's `/discover` answer: [hosts], or the [error] it failed with. */
@Immutable
data class DirectoryAnswer(val rendezvous: String, val hosts: List<PublicHost>?, val error: String?)

/** A configured DM relay and whether it is in `nostr_relays_up`. */
@Immutable
data class RelayLink(val url: String, val connected: Boolean)

/**
 * The Blossom servers of the account card: [emoji] is `emoji_blob_server`, [dmFiles]
 * `dm_blob_server`, [choices] `blob_server_choices`, [added] the person's own `blob_servers`.
 */
@Immutable
data class BlobServers(
    val emoji: String? = null,
    val dmFiles: String? = null,
    val choices: List<String> = emptyList(),
    val added: List<String> = emptyList(),
)

/** `identity_backup::Summary`: a backup found in the Drive app folder. */
@Immutable
data class BackupSummary(val pubkey: String, val displayName: String, val protected: Boolean)
