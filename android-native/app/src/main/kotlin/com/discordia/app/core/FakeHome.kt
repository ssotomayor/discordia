package com.discordia.app.core

import com.discordia.app.model.BackupSummary
import com.discordia.app.model.BlobServers
import com.discordia.app.model.DirectoryAnswer
import com.discordia.app.model.GeoPoint
import com.discordia.app.model.LastSession
import com.discordia.app.model.PublicHost
import com.discordia.app.model.RelayCount
import com.discordia.app.model.RelayLink
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** [FakeCore]'s home screen: the rendezvous list and its directory, the account card's settings, Drive backups. */
internal class FakeHome(private val people: List<FakePerson>) {

    private val lastFlow = MutableStateFlow<LastSession?>(LastSession("purple-fox-42"))
    val lastSession: StateFlow<LastSession?> = lastFlow.asStateFlow()

    val connectError = MutableStateFlow<String?>(null)

    private val rendezvousFlow = MutableStateFlow(listOf(RENDEZVOUS, LAN_RENDEZVOUS))
    val rendezvous: StateFlow<List<String>> = rendezvousFlow.asStateFlow()

    val relays: StateFlow<RelayCount> = MutableStateFlow(
        RelayCount(
            up = 3,
            total = 4,
            links = listOf(
                RelayLink("wss://relay.damus.io", connected = true),
                RelayLink("wss://nos.lol", connected = true),
                RelayLink("wss://relay.primal.net", connected = true),
                RelayLink("wss://relay.nostr.band", connected = false),
            ),
        ),
    ).asStateFlow()

    private val blobFlow = MutableStateFlow(BlobServers(emoji = PRESETS[0], dmFiles = PRESETS[2], choices = PRESETS))
    val blobServers: StateFlow<BlobServers> = blobFlow.asStateFlow()

    private val backups = LinkedHashMap<String, BackupSummary>().apply {
        put(people[3].pubkey, BackupSummary(people[3].pubkey, people[3].name, protected = false))
        put(people[4].pubkey, BackupSummary(people[4].pubkey, people[4].name, protected = true))
    }
    private var backupAttempts = 0

    fun remember(label: String) {
        lastFlow.value = LastSession(label)
    }

    fun addRendezvous(url: String) = rendezvousFlow.update { if (url in it) it else it + url }

    fun removeRendezvous(url: String) = rendezvousFlow.update { list -> (list - url).ifEmpty { listOf(RENDEZVOUS) } }

    /** The code's rendezvous, as `find_code` asks them all. */
    suspend fun findCode(code: String): String? {
        delay(LOOKUP)
        return RENDEZVOUS.takeIf { code == "purple-fox-42" || HOSTS.any { it.shortcode == code } }
    }

    suspend fun discover(): List<DirectoryAnswer> {
        delay(LOOKUP)
        return rendezvousFlow.value.map { url ->
            if (url == RENDEZVOUS) {
                DirectoryAnswer(url, HOSTS, null)
            } else {
                DirectoryAnswer(url, null, "fetch: error sending request for url (${url.replace("ws", "http")}/discover)")
            }
        }
    }

    fun setEmoji(url: String?) = blobFlow.update { it.copy(emoji = url) }

    fun addEmoji(address: String): Result<Unit> {
        val url = address.trim().trimEnd('/')
        val host = url.removePrefix("https://")
        if (host == url || host.isEmpty() || host.any { it.isWhitespace() }) {
            return Result.failure(CoreError("The address must start with https://."))
        }
        blobFlow.update { held -> held.withServer(url).copy(emoji = url) }
        return Result.success(Unit)
    }

    fun removeServer(url: String) = blobFlow.update { held ->
        val added = held.added - url
        held.copy(
            added = added,
            choices = PRESETS + added,
            emoji = if (held.emoji == url) PRESETS[0] else held.emoji,
            dmFiles = if (held.dmFiles == url) PRESETS[2] else held.dmFiles,
        )
    }

    fun setDmFiles(url: String?) = blobFlow.update { it.copy(dmFiles = url) }

    fun addDmFiles(address: String): Result<Unit> {
        val url = address.trim().trimEnd('/')
        if (!url.startsWith("https://") || url.length <= "https://".length) return Result.failure(CoreError("Invalid file server URL."))
        val host = url.removePrefix("https://").substringBefore('/').substringBefore(':')
        if (host == "localhost" || host.endsWith(".local") || host.endsWith(".localhost")) {
            return Result.failure(CoreError("Files require a public HTTPS address."))
        }
        blobFlow.update { held -> held.withServer(url).copy(dmFiles = url) }
        return Result.success(Unit)
    }

    private fun BlobServers.withServer(url: String): BlobServers {
        if (url in PRESETS || url in added) return this
        val more = (added + url).take(8)
        return copy(added = more, choices = PRESETS + more)
    }

    /** Every other attempt fails, so the Failed state can be seen. */
    suspend fun backUp(pubkey: String, name: String, password: String?): Result<Unit> {
        if (password != null && password.codePointCount(0, password.length) < 8) {
            return Result.failure(CoreError("a backup password needs at least 8 characters"))
        }
        delay(DRIVE)
        if (backupAttempts++ % 2 == 1) return Result.failure(CoreError("Google Drive answered 503 Service Unavailable"))
        backups[pubkey] = BackupSummary(pubkey, name, protected = password != null)
        return Result.success(Unit)
    }

    suspend fun list(): Result<List<BackupSummary>> {
        delay(DRIVE)
        return Result.success(backups.values.sortedBy { it.displayName.lowercase() })
    }

    /** The name a restore signs in under, once [password] opens it. */
    suspend fun open(pubkey: String, password: String?): Result<String> {
        delay(SHORT)
        val backup = backups[pubkey] ?: return Result.failure(CoreError("Couldn't open the backup."))
        if (backup.protected) {
            if (password == null) return Result.failure(CoreError("this backup needs its password"))
            if (password != SAMPLE_PASSWORD) return Result.failure(CoreError("wrong password for this backup"))
        }
        return Result.success(backup.displayName)
    }

    companion object {
        const val RENDEZVOUS = "wss://rendezvous.discordia.world"
        const val LAN_RENDEZVOUS = "ws://192.168.0.61:7700"

        /** Opens the protected sample backup. */
        const val SAMPLE_PASSWORD = "correct horse"

        private const val LOOKUP = 600L
        private const val DRIVE = 1200L
        private const val SHORT = 250L

        private val PRESETS = listOf("https://blossom.nostr.build", "https://blossom.primal.net", "https://blossom.yakihonne.com")

        /** One per continent and then some; the last said nowhere, so it has no pin (trap 25). */
        val HOSTS = listOf(
            PublicHost("friday-game-night", "Friday Game Night", "Board games every Friday, all welcome", 4, true, GeoPoint(38.7, -9.1)),
            PublicHost("sambaroom", null, null, 31, false, GeoPoint(-23.5, -46.6)),
            PublicHost("tokyo-makers", "Tokyo Makers", "Soldering, sewing and 3D printing", 12, true, GeoPoint(35.7, 139.7)),
            PublicHost("lagos-devs", "Lagos Devs", null, 400, false, GeoPoint(6.5, 3.4)),
            PublicHost("harbour-books", "Harbour Book Club", "One novel a month", 7300, true, GeoPoint(-33.9, 151.2)),
            PublicHost("north-trails", "North Trails", "Hiking around the lakes", 2, false, GeoPoint(43.7, -79.4)),
            PublicHost("night-owls", "Night Owls", "Late-night chat, no fixed place", 9, false, null),
        )
    }
}
