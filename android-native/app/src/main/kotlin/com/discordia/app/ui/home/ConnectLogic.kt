package com.discordia.app.ui.home

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.DirectoryAnswer
import com.discordia.app.model.PublicHost

/** The rendezvous drops a host at 60 s, so one quiet past this may already be gone. */
const val HOST_STALE_AFTER_SECS = 45L

enum class JoinBy { Url, Code, Nothing }

/** `join_by`: a typed address beats a code; a code needs a rendezvous to be looked up in. */
fun joinBy(serverUrl: String, code: String, rendezvous: List<String>): JoinBy = when {
    serverUrl.isNotBlank() -> JoinBy.Url
    code.isNotBlank() && rendezvous.isNotEmpty() -> JoinBy.Code
    else -> JoinBy.Nothing
}

/** A listed host the person picked, so its code is asked of the rendezvous that listed it. */
data class Picked(val rendezvous: String, val code: String)

/**
 * Where [typed] is looked up: the rendezvous it was picked from, or the only one there is.
 * Null means every rendezvous must be asked (as the desktop's code field does).
 */
fun codeRendezvous(typed: String, picked: Picked?, rendezvous: List<String>): String? =
    picked?.takeIf { it.code == typed }?.rendezvous ?: rendezvous.singleOrNull()

/** `freshness`: when it last answered, and whether that is recent enough to trust. */
data class Freshness(val label: StringKey, val argument: String?, val fresh: Boolean)

fun freshness(idleSecs: Long): Freshness = when {
    idleSecs <= 25 -> Freshness(StringKey("active now"), null, true)
    idleSecs < HOST_STALE_AFTER_SECS -> Freshness(StringKey("active {0}s ago"), idleSecs.toString(), true)
    idleSecs < 3600 -> Freshness(StringKey("quiet {0}m"), (idleSecs / 60).toString(), false)
    else -> Freshness(StringKey("quiet {0}h"), (idleSecs / 3600).toString(), false)
}

/** `initials`: two letters tell rows apart without inventing an avatar. */
fun initials(name: String): String {
    val out = StringBuilder()
    var inWord = false
    var taken = 0
    var i = 0
    while (i < name.length && taken < 2) {
        val cp = name.codePointAt(i)
        val alphanumeric = Character.isLetterOrDigit(cp)
        if (alphanumeric && !inWord) {
            out.appendCodePoint(cp)
            taken++
        }
        inWord = alphanumeric
        i += Character.charCount(cp)
    }
    return out.toString().uppercase()
}

/** `Listed`: codes are unique only within one rendezvous, so the pair is a row's identity. */
data class Listed(val rendezvous: String, val host: PublicHost) {
    val key: String get() = listedKey(rendezvous, host.shortcode)
    val title: String get() = host.name ?: host.shortcode
}

fun listedKey(rendezvous: String, code: String) = "$rendezvous $code"

/** `merge`: every rendezvous's hosts in list order, and the ones that did not answer. */
fun merge(answers: List<DirectoryAnswer>): Pair<List<Listed>, List<Pair<String, String>>> {
    val hosts = ArrayList<Listed>()
    val failed = ArrayList<Pair<String, String>>()
    for (answer in answers) {
        val listed = answer.hosts
        if (listed != null) {
            listed.mapTo(hosts) { Listed(answer.rendezvous, it) }
        } else {
            failed.add(answer.rendezvous to answer.error.orEmpty())
        }
    }
    return hosts to failed
}

/** The row a picked code points at: on the rendezvous it was picked from, when that is known. */
fun selectedKey(list: List<Listed>, pickedCode: String, pickedRendezvous: String?): String? =
    list.firstOrNull { it.host.shortcode == pickedCode && (pickedRendezvous == null || it.rendezvous == pickedRendezvous) }?.key

/** A host on the globe: only one that said where it is. */
data class GlobePin(val code: String, val label: String, val point: SpherePoint, val focus: Focus, val fresh: Boolean)

fun pinsOf(list: List<Listed>): List<GlobePin> = list.mapNotNull { listed ->
    val place = listed.host.location ?: return@mapNotNull null
    val (point, focus) = GlobeGeometry.coordinates(place) ?: return@mapNotNull null
    GlobePin(
        code = listed.key,
        label = "${listed.title} · ${rendezvousLabel(listed.rendezvous)}",
        point = point,
        focus = focus,
        fresh = listed.host.idleSecs < HOST_STALE_AFTER_SECS,
    )
}

enum class DirectoryState { Loading, Unreachable, Empty, Listed }

fun directoryState(answers: List<DirectoryAnswer>?, rendezvousCount: Int): DirectoryState {
    if (answers == null) return DirectoryState.Loading
    val (hosts, failed) = merge(answers)
    return when {
        hosts.isEmpty() && failed.isNotEmpty() && failed.size == rendezvousCount -> DirectoryState.Unreachable
        hosts.isEmpty() -> DirectoryState.Empty
        else -> DirectoryState.Listed
    }
}

/** `ConnectionErrorPanel`: the first paragraph is the explanation, the rest the diagnostics. */
fun splitDiagnostics(message: String): Pair<String, String> {
    val at = message.indexOf("\n\n")
    return if (at < 0) message to "" else message.substring(0, at) to message.substring(at + 2)
}
