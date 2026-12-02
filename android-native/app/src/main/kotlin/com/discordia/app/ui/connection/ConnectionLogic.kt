package com.discordia.app.ui.connection

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.Topology
import com.discordia.app.model.Transport

/** `topology::Seal`: how protected a leg is. */
enum class Seal { EndToEnd, InTransit, Local }

fun Seal.chip(): StringKey = when (this) {
    Seal.EndToEnd -> StringKey("end to end")
    Seal.InTransit -> StringKey("in transit")
    Seal.Local -> StringKey("stays local")
}

/**
 * `topology::Leg`. [what] and [node] are catalog keys; [where] is drawn as it is; [note] is
 * English that may carry arguments, so it goes through `I18n.message` as `i18n::message` takes it.
 */
data class Leg(
    val what: String,
    val node: String,
    val where: String,
    val seal: Seal,
    val note: String,
    val holdsDb: Boolean,
    val travels: Boolean,
    val via: String?,
)

/** `db_line`. */
fun databaseLine(topology: Topology): StringKey = if (topology.selfHosting) {
    StringKey("On this disk. You are the server, so every message, member and guild row is a file here and nowhere else.")
} else {
    StringKey("On the server's disk, not yours. Messages live only in its database (this client holds what it fetched, in memory).")
}

/** `you`, under the left box. */
fun youLabel(topology: Topology): StringKey = if (topology.selfHosting) StringKey("host + client") else StringKey("this client")

/** `TopologyDialog`'s legs, in its order. */
fun legs(topology: Topology): List<Leg> {
    val relayHop = if (topology.transport == Transport.QuicRelayed) "via relay" else null
    val gateway = gatewayLeg(topology, relayHop)
    val out = mutableListOf(gateway)
    val relays = topology.relays
    out += Leg(
        what = "direct messages",
        node = "Nostr relays",
        where = when (relays.size) {
            0 -> "no relay connected"
            1 -> relays[0]
            else -> "${relays[0]} and ${relays.size - 1} more"
        },
        seal = Seal.EndToEnd,
        note = "Nostr relays, never the gateway. Sealed to the recipient's key and wrapped again so the relay cannot see who sent it. The relay stores the ciphertext and cannot be made to forget it.",
        holdsDb = false,
        travels = true,
        via = null,
    )
    if (topology.inVoice) {
        out += Leg(
            what = "voice · screen",
            node = "SFU",
            where = if (topology.voiceBundled) "an SFU on this machine" else "the SFU this server uses",
            seal = if (topology.voiceSealed) Seal.EndToEnd else Seal.InTransit,
            note = if (topology.voiceSealed) {
                "Frames are encrypted before they leave. The SFU forwards what it cannot decrypt — including one you run yourself."
            } else {
                "No media key for this channel yet. Until one arrives the SFU is trusted with the frames."
            },
            holdsDb = false,
            travels = true,
            via = null,
        )
    }
    topology.rendezvous?.let { rendezvous ->
        out += Leg(
            what = "discovery",
            node = "Rendezvous",
            where = rendezvous,
            seal = Seal.InTransit,
            note = if (topology.selfHosting) {
                val listed = if (topology.listedPublic) ", and this guild is listed in its public directory" else ""
                val relaying = if (relayHop != null) " except while relaying, as above" else ""
                "This machine registered here so a friend can find it by code. It holds your address and your key$listed. " +
                    "No message or frame passes through it$relaying."
            } else {
                "It answered your join code with the host's address, so it knows you asked for that code and it saw your IP. " +
                    "Nothing you say afterwards goes through it unless the connection is relayed."
            },
            holdsDb = false,
            travels = true,
            via = null,
        )
    }
    out += Leg(
        what = "your key",
        node = "Stays here",
        where = "never sent",
        seal = Seal.Local,
        note = "The private half never leaves. It signs a login for the exact address you dialled, so a signature for one server is useless to another.",
        holdsDb = false,
        travels = false,
        via = null,
    )
    return out
}

private fun gatewayLeg(topology: Topology, via: String?): Leg {
    val (where, seal, note) = when {
        topology.selfHosting -> Triple(
            "loopback on this machine",
            Seal.Local,
            "The gateway is a thread in this process. This leg never reaches a network interface.",
        )
        topology.transport == Transport.Quic -> Triple(
            topology.origin,
            Seal.EndToEnd,
            "QUIC straight to the host, authenticated by its key. Nobody in between can read it. The host sees your IP address.",
        )
        topology.transport == Transport.QuicRelayed -> Triple(
            topology.origin,
            Seal.EndToEnd,
            "Carried by the rendezvous relay. It forwards ciphertext and sees only the two keys — but it, not the host, learns your address.",
        )
        topology.transport == Transport.Proxied -> Triple(
            topology.origin,
            Seal.InTransit,
            "TLS to a proxy in front of the gateway. The proxy's operator — usually the server's — can read this leg. Nobody else on the path can.",
        )
        else -> Triple(
            topology.origin,
            Seal.Local,
            "A plain WebSocket to this machine. Allowed only because it is loopback.",
        )
    }
    return Leg(
        what = "channels · members",
        node = if (topology.selfHosting) "Your own server" else "Server",
        where = where,
        seal = seal,
        note = note,
        holdsDb = true,
        travels = true,
        via = via,
    )
}

/** `ellipsize`: the middle goes, so the port stays. */
fun ellipsize(raw: String, max: Int): String {
    val points = raw.codePoints().toArray()
    if (points.size <= max) return raw
    val keep = (max - 1).coerceAtLeast(0) / 2
    val head = String(points, 0, keep)
    val tail = String(points, points.size - keep, keep)
    return "$head…$tail"
}
