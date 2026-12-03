package com.discordia.app.core

import com.discordia.app.model.ActivityInfo
import com.discordia.app.model.ActivityKind
import com.discordia.app.model.AgentLabel
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelAccess
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChannelPosition
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.DmRow
import com.discordia.app.model.GlobalXp
import com.discordia.app.model.Guild
import com.discordia.app.model.GuildAbilities
import com.discordia.app.model.Identity
import com.discordia.app.model.LevelTier
import com.discordia.app.model.Leveling
import com.discordia.app.model.Member
import com.discordia.app.model.MemberAbilities
import com.discordia.app.model.MemberSort
import com.discordia.app.model.MyAccount
import com.discordia.app.model.MyVoice
import com.discordia.app.model.Presence
import com.discordia.app.model.ProfileCard
import com.discordia.app.model.Role
import com.discordia.app.model.TrackStats
import com.discordia.app.model.VoiceOccupant
import com.discordia.app.model.VoicePhase
import com.discordia.app.model.VoiceSignal
import com.discordia.app.model.progress
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

internal class FakePerson(val name: String, val pubkey: String, val npub: String)

/**
 * The guild side of a sample session: every row kind and indicator the channel column, the
 * member list and the profile card can draw. [FakeCore] owns the selection and calls in here.
 */
internal class FakeWorkspace(
    private val people: List<FakePerson>,
    private val me: () -> Identity?,
    private val operator: () -> Boolean,
) {
    private enum class Perm { ManageChannels, Kick, Ban, ManageRoles, ManageGuild, Invite, Disconnect }

    /** A guild as stored: a null [owner] means mine, so it follows whoever signs in. */
    private class GuildSeed(
        val id: String,
        var name: String,
        var owner: String?,
        var accent: Long?,
        var leveling: Leveling,
        val perms: Set<Perm>,
        var public: Boolean,
        var muted: Boolean = false,
        val liveEvent: String? = null,
        var iconImage: String? = FakeMedia.sentinel("icon:$id", "png").takeIf { id.hashCode() % 2 == 0 },
    )

    private data class Seat(
        val pubkey: String,
        val presence: Presence,
        val mobile: Boolean = false,
        val bot: Boolean = false,
        val roles: List<String> = emptyList(),
        val xp: Long = 0,
        val status: String? = null,
        val activity: ActivityInfo? = null,
        val agent: AgentLabel? = null,
    )

    private data class Seated(
        val channelId: String,
        val pubkey: String,
        val muted: Boolean = false,
        val deafened: Boolean = false,
        val speaking: Boolean = false,
        val camera: Boolean = false,
        val sharing: Boolean = false,
        val sound: String? = null,
    )

    private val guildSeeds = mutableListOf<GuildSeed>()
    private val channelStore = mutableListOf<Channel>()
    private val mutedChannels = HashSet<String>()
    private val seats = HashMap<String, MutableList<Seat>>()
    private val roleStore = HashMap<String, List<Role>>()
    private val seated = mutableListOf<Seated>()
    private val watchingScreen = HashSet<String>()
    private val watchingCamera = HashSet<String>()
    private val volumes = HashMap<String, Int>()
    private val localMutes = HashSet<String>()
    private val contacts = HashSet<String>()
    private var defaultGuild: String? = null
    private var selectedGuild: String? = null
    private var serverOperator: String? = null

    private val guildsFlow = MutableStateFlow<List<Guild>>(emptyList())
    val guilds: StateFlow<List<Guild>> = guildsFlow.asStateFlow()
    private val channelsFlow = MutableStateFlow<List<Channel>>(emptyList())
    val channels: StateFlow<List<Channel>> = channelsFlow.asStateFlow()
    private val membersFlow = MutableStateFlow<List<Member>>(emptyList())
    val members: StateFlow<List<Member>> = membersFlow.asStateFlow()
    private val rolesFlow = MutableStateFlow<List<Role>>(emptyList())
    val roles: StateFlow<List<Role>> = rolesFlow.asStateFlow()
    private val occupantsFlow = MutableStateFlow<List<VoiceOccupant>>(emptyList())
    val occupants: StateFlow<List<VoiceOccupant>> = occupantsFlow.asStateFlow()
    val voice = MutableStateFlow(MyVoice(cameraAvailable = true, screenAvailable = true))
    private val accountFlow = MutableStateFlow<MyAccount?>(null)
    val account: StateFlow<MyAccount?> = accountFlow.asStateFlow()
    val dms = MutableStateFlow(sampleDms())

    fun load(server: Int) {
        clear()
        val mine = me()?.pubkey
        when (server) {
            0 -> loadFirst()
            1 -> loadSecond()
            else -> loadAdHoc()
        }
        serverOperator = if (operator()) mine else people[4].pubkey.takeIf { server == 1 }
        publishAll()
    }

    fun loadAdHocNamed(name: String) {
        clear()
        val id = "adhoc#guild"
        guildSeeds += GuildSeed(id, name, people[1].pubkey, null, Leveling(enabled = false), emptySet(), public = true)
        channelStore += sampleChannels(id)
        seats[id] = mutableListOf(Seat(people[1].pubkey, Presence.Online), selfSeat())
        roleStore[id] = emptyList()
        publishAll()
    }

    fun clear() {
        guildSeeds.clear()
        channelStore.clear()
        mutedChannels.clear()
        seats.clear()
        roleStore.clear()
        seated.clear()
        watchingScreen.clear()
        watchingCamera.clear()
        selectedGuild = null
        defaultGuild = null
        serverOperator = null
        voice.value = MyVoice(cameraAvailable = true, screenAvailable = true)
        publishAll()
    }

    val defaultGuildId: String? get() = defaultGuild ?: guildSeeds.firstOrNull()?.id

    /** Where newcomers land; null is the system guilds. */
    val serverDefault: String? get() = defaultGuild

    fun select(guildId: String?) {
        selectedGuild = guildId
        publishMembers()
        publishAccount()
    }

    fun markRead(channelId: String) {
        edit(channelId) { it.copy(unread = false, mentions = 0) }
    }

    // Guilds.

    fun setGuildMuted(guildId: String, muted: Boolean) {
        guildSeeds.firstOrNull { it.id == guildId }?.muted = muted
        publishAll()
    }

    fun setDefault(guildId: String?) {
        defaultGuild = guildId
        publishGuilds()
    }

    fun transfer(guildId: String, pubkey: String) {
        guildSeeds.firstOrNull { it.id == guildId }?.owner = pubkey
        publishAll()
    }

    /** Deleting and leaving look the same from here: the guild is gone from this client. */
    fun drop(guildId: String) {
        guildSeeds.removeAll { it.id == guildId }
        val gone = channelStore.filter { it.guildId == guildId }.mapTo(HashSet()) { it.id }
        channelStore.removeAll { it.id in gone }
        seated.removeAll { it.channelId in gone }
        seats.remove(guildId)
        if (defaultGuild == guildId) defaultGuild = null
        if (voice.value.channelId in gone) voice.value = MyVoice(cameraAvailable = true, screenAvailable = true)
        publishAll()
    }

    fun guildName(guildId: String): String? = guildSeeds.firstOrNull { it.id == guildId }?.name

    // What guild settings and Add guild change (`FakeGuildAdmin`).

    fun setProfile(guildId: String, name: String, iconImage: String?) = editGuild(guildId) {
        it.name = name
        it.iconImage = iconImage
    }

    fun setAccent(guildId: String, argb: Long?) = editGuild(guildId) { it.accent = argb }

    fun setLeveling(guildId: String, leveling: Leveling) = editGuild(guildId) { it.leveling = leveling }

    fun setPublic(guildId: String, listed: Boolean) = editGuild(guildId) { it.public = listed }

    private fun editGuild(guildId: String, change: (GuildSeed) -> Unit) {
        guildSeeds.firstOrNull { it.id == guildId }?.let(change) ?: return
        publishAll()
    }

    /** [owner] null is mine: a guild I created; anyone else's is one I joined. */
    fun addGuild(id: String, name: String, owner: String?, listed: Boolean) {
        if (guildSeeds.any { it.id == id }) return
        guildSeeds += GuildSeed(id, name, owner, null, Leveling(), emptySet(), listed)
        channelStore += sampleChannels(id)
        seats[id] = buildList {
            add(selfSeat())
            owner?.let { add(Seat(it, Presence.Online, xp = 120)) }
            add(Seat(people[8].pubkey, Presence.Away, xp = 40))
        }.toMutableList()
        roleStore[id] = emptyList()
        publishAll()
    }

    fun rolesOf(guildId: String): List<Role> = roleStore[guildId].orEmpty().sortedBy { it.position }

    /** A role gone is also gone from everyone who held it. */
    fun setRoles(guildId: String, roles: List<Role>) {
        roleStore[guildId] = roles
        val kept = roles.mapTo(HashSet()) { it.id }
        seats[guildId]?.replaceAll { seat -> seat.copy(roles = seat.roles.filter { it in kept }) }
        publishMembers()
    }

    fun canBan(guildId: String): Boolean {
        val seed = guildSeeds.firstOrNull { it.id == guildId } ?: return false
        return (seed.owner ?: me()?.pubkey) == me()?.pubkey || Perm.Ban in seed.perms
    }

    fun isPublic(guildId: String): Boolean = guildSeeds.firstOrNull { it.id == guildId }?.public == true

    // Channels.

    fun createChannel(guildId: String, name: String, kind: ChannelKind, divider: DividerStyle) {
        val last = channelStore.filter { it.guildId == guildId }.maxOfOrNull { it.position } ?: -1
        channelStore += Channel("$guildId/${name.lowercase()}-${channelStore.size}", guildId, name, kind, null, last + 1, divider = divider)
        publishChannels()
    }

    fun updateChannel(channelId: String, name: String, topic: String?, divider: DividerStyle?) =
        edit(channelId) { it.copy(name = name, topic = topic, divider = divider ?: it.divider) }

    fun setReadOnly(channelId: String, readOnly: Boolean) = edit(channelId) { it.copy(readOnly = readOnly) }

    fun setMarkdown(channelId: String, markdown: Boolean) = edit(channelId) { it.copy(markdown = markdown) }

    fun setAccess(channelId: String, access: ChannelAccess?) = edit(channelId) { it.copy(access = access) }

    fun deleteChannel(channelId: String) {
        channelStore.removeAll { it.id == channelId }
        seated.removeAll { it.channelId == channelId }
        publishAll()
    }

    fun reorder(positions: List<ChannelPosition>) {
        for (p in positions) {
            val i = channelStore.indexOfFirst { it.id == p.channelId }
            if (i >= 0) channelStore[i] = channelStore[i].copy(position = p.position)
        }
        publishChannels()
    }

    fun setChannelMuted(channelId: String, muted: Boolean) {
        if (muted) mutedChannels += channelId else mutedChannels -= channelId
        publishAll()
    }

    fun channel(channelId: String): Channel? = channelsFlow.value.firstOrNull { it.id == channelId }

    private fun edit(channelId: String, change: (Channel) -> Channel) {
        val i = channelStore.indexOfFirst { it.id == channelId }
        if (i < 0) return
        channelStore[i] = change(channelStore[i])
        publishAll()
    }

    // Voice.

    fun join(channelId: String) {
        val mine = me()?.pubkey ?: return
        val guild = channelStore.firstOrNull { it.id == channelId } ?: return
        seated.removeAll { it.pubkey == mine }
        val v = voice.value
        seated += Seated(channelId, mine, muted = v.muted, deafened = v.deafened)
        voice.value = v.copy(
            phase = VoicePhase.Connecting,
            channelId = channelId,
            channelName = guild.name,
            guildName = guildName(guild.guildId).orEmpty(),
        )
        publishVoice()
    }

    fun connected() {
        val v = voice.value
        if (v.phase == VoicePhase.Connecting) voice.value = v.copy(phase = VoicePhase.Connected, pingMs = 38, bitrateKbps = 64)
        publishVoice()
    }

    fun leave() {
        val mine = me()?.pubkey
        seated.removeAll { it.pubkey == mine }
        watchingScreen.clear()
        watchingCamera.clear()
        val v = voice.value
        voice.value = v.copy(
            phase = VoicePhase.Idle,
            channelId = null,
            channelName = null,
            guildName = "",
            pingMs = null,
            cameraOn = false,
            cameraStarting = false,
            sharing = false,
            soundboardOpen = false,
            error = null,
        )
        publishVoice()
    }

    fun updateVoice(change: (MyVoice) -> MyVoice) {
        voice.value = change(voice.value)
        val v = voice.value
        val mine = me()?.pubkey
        val i = seated.indexOfFirst { it.pubkey == mine }
        if (i >= 0) seated[i] = seated[i].copy(muted = v.muted, deafened = v.deafened, camera = v.cameraOn, sharing = v.sharing)
        publishVoice()
    }

    /** Everyone else in my call, for the script to move. */
    fun othersInCall(): List<String> {
        val mine = me()?.pubkey
        val channel = seated.firstOrNull { it.pubkey == mine }?.channelId ?: return emptyList()
        return seated.filter { it.channelId == channel && it.pubkey != mine }.map { it.pubkey }
    }

    fun isSharing(pubkey: String): Boolean = seated.any { it.pubkey == pubkey && it.sharing }

    fun hasCamera(pubkey: String): Boolean = seated.any { it.pubkey == pubkey && it.camera }

    fun setSpeaking(pubkey: String, speaking: Boolean) = seat(pubkey) { it.copy(speaking = speaking) }

    fun setSharing(pubkey: String, on: Boolean) {
        if (!on) watchingScreen -= pubkey
        seat(pubkey) { it.copy(sharing = on) }
    }

    fun setCamera(pubkey: String, on: Boolean) {
        if (!on) watchingCamera -= pubkey
        seat(pubkey) { it.copy(camera = on) }
    }

    fun setSound(pubkey: String, sound: String?) = seat(pubkey) { it.copy(sound = sound) }

    fun setLocalMute(pubkey: String, muted: Boolean) {
        if (muted) localMutes += pubkey else localMutes -= pubkey
        publishVoice()
    }

    private fun seat(pubkey: String, change: (Seated) -> Seated) {
        val i = seated.indexOfFirst { it.pubkey == pubkey }
        if (i < 0) return
        seated[i] = change(seated[i])
        publishVoice()
    }

    fun toggleWatch(screen: Boolean, pubkey: String) {
        val set = if (screen) watchingScreen else watchingCamera
        if (!set.remove(pubkey)) set += pubkey
        publishVoice()
    }

    fun setVolume(pubkey: String, percent: Int) {
        volumes[pubkey] = percent
        publishVoice()
    }

    fun disconnect(guildId: String, pubkey: String) {
        val inGuild = channelStore.filter { it.guildId == guildId }.mapTo(HashSet()) { it.id }
        seated.removeAll { it.pubkey == pubkey && it.channelId in inGuild }
        publishAll()
    }

    // Members.

    fun removeMember(guildId: String, pubkey: String) {
        seats[guildId]?.removeAll { it.pubkey == pubkey }
        disconnect(guildId, pubkey)
    }

    fun setRole(guildId: String, pubkey: String, roleId: String, assigned: Boolean) = editSeat(guildId, pubkey) {
        it.copy(roles = if (assigned) (it.roles - roleId) + roleId else it.roles - roleId)
    }

    fun addXp(guildId: String, pubkey: String, delta: Long) = editSeat(guildId, pubkey) {
        it.copy(xp = (it.xp + delta).coerceAtLeast(0))
    }

    fun setXp(guildId: String, pubkey: String, xp: Long) = editSeat(guildId, pubkey) { it.copy(xp = xp.coerceAtLeast(0)) }

    private fun editSeat(guildId: String, pubkey: String, change: (Seat) -> Seat) {
        val list = seats[guildId] ?: return
        val i = list.indexOfFirst { it.pubkey == pubkey }
        if (i < 0) return
        list[i] = change(list[i])
        publishMembers()
        publishAccount()
    }

    // Profiles.

    fun toggleContact(pubkey: String, keep: Boolean) {
        if (keep) contacts += pubkey else contacts -= pubkey
    }

    /** `ProfileCard`'s memo: [inGuild] off for the DM panel, which shows no guild data. */
    fun profile(pubkey: String, inGuild: Boolean): ProfileCard {
        val guild = selectedGuild?.takeIf { inGuild }
        val seat = guild?.let { id -> seats[id]?.firstOrNull { it.pubkey == pubkey } }
            ?: seats.values.firstNotNullOfOrNull { list -> list.firstOrNull { it.pubkey == pubkey } }
        val rules = guild?.let { id -> guildSeeds.firstOrNull { it.id == id }?.leveling } ?: Leveling()
        val held = guild?.let { id -> roleStore[id].orEmpty().filter { seat?.roles?.contains(it.id) == true } }.orEmpty()
        val totalXp = seats.values.sumOf { list -> list.firstOrNull { it.pubkey == pubkey }?.xp ?: 0L }
        return ProfileCard(
            pubkey = pubkey,
            name = nameOf(pubkey),
            presence = seat?.presence ?: Presence.Offline,
            customStatus = seat?.status,
            activity = seat?.activity,
            bio = BIOS[pubkey.take(2)],
            roles = held.sortedBy { it.position },
            progress = guild?.let { progress(rules, seat?.xp ?: 0L) },
            global = GlobalXp(totalXp + 140, servers = 2).takeIf { pubkey != FakeChat.BOT_KEY && pubkey.hashCode() % 3 != 0 },
            isSelf = pubkey == me()?.pubkey,
            isContact = pubkey in contacts,
            avatar = FakeMedia.avatarOf(pubkey),
            banner = FakeMedia.bannerOf(pubkey),
        )
    }

    fun nameOf(pubkey: String): String = when {
        pubkey == me()?.pubkey -> me()?.displayName.orEmpty()
        pubkey == FakeChat.BOT_KEY -> "dice"
        pubkey == AGENT_KEY -> "scribe"
        else -> people.firstOrNull { it.pubkey == pubkey }?.name ?: (pubkey.take(8) + "…")
    }

    // Publishing: everything a row shows is worked out here, as the core would.

    private fun publishAll() {
        publishChannels()
        publishGuilds()
        publishMembers()
        publishVoice()
        publishAccount()
    }

    private fun guildMuted(guildId: String) = guildSeeds.firstOrNull { it.id == guildId }?.muted == true

    private fun publishChannels() {
        channelsFlow.value = channelStore.map {
            it.copy(muted = it.id in mutedChannels || guildMuted(it.guildId), ownMute = it.id in mutedChannels)
        }
    }

    private fun publishGuilds() {
        val mine = me()?.pubkey
        guildsFlow.value = guildSeeds.map { seed ->
            val owner = seed.owner ?: mine.orEmpty()
            val iOwn = owner == mine
            val own = channelsFlow.value.filter { it.guildId == seed.id && it.kind == ChannelKind.Text }
            val isDefault = defaultGuild == seed.id
            Guild(
                id = seed.id,
                name = seed.name,
                icon = null,
                ownerPubkey = owner,
                accent = seed.accent,
                unread = !seed.muted && own.any { it.unread && !it.muted },
                mentions = own.sumOf { it.mentions },
                muted = seed.muted,
                liveEvent = seed.liveEvent,
                leveling = seed.leveling,
                iconImage = seed.iconImage,
                can = GuildAbilities(
                    manageChannels = iOwn || Perm.ManageChannels in seed.perms,
                    invite = iOwn || Perm.Invite in seed.perms || Perm.ManageGuild in seed.perms,
                    manageGuild = iOwn || Perm.ManageGuild in seed.perms,
                    manageRoles = iOwn || Perm.ManageRoles in seed.perms,
                    owner = iOwn,
                    canBeDefault = operator() && seed.public,
                    isDefault = isDefault,
                    canDelete = iOwn && !isDefault,
                ),
            )
        }.sortedBy { if (it.can.owner) 0 else 1 }
    }

    private fun publishMembers() {
        val guildId = selectedGuild
        rolesFlow.value = guildId?.let { roleStore[it] }.orEmpty().sortedBy { it.position }
        membersFlow.value = guildId?.let { membersOf(it) }.orEmpty()
    }

    fun membersOf(guildId: String): List<Member> {
        val seed = guildSeeds.firstOrNull { it.id == guildId } ?: return emptyList()
        val mine = me()?.pubkey
        val owner = seed.owner ?: mine
        val iOwn = owner == mine
        val inGuild = channelStore.filter { it.guildId == guildId }.mapTo(HashSet()) { it.id }
        return seats[guildId].orEmpty().map { seat ->
            val call = seated.firstOrNull { it.pubkey == seat.pubkey && it.channelId in inGuild }
            val isSelf = seat.pubkey == mine
            val protected = isSelf || seat.pubkey == owner
            Member(
                pubkey = seat.pubkey,
                name = nameOf(seat.pubkey),
                online = seat.presence != Presence.Offline,
                mobile = seat.mobile,
                bot = seat.bot,
                username = nameOf(seat.pubkey),
                presence = seat.presence,
                roles = seat.roles,
                xp = seat.xp,
                owner = seat.pubkey == owner,
                operator = seat.pubkey == serverOperator,
                agent = seat.agent,
                subtitle = seat.activity?.let { it.kind.verb + " " + it.name } ?: seat.status,
                subtitleIsActivity = seat.activity != null,
                inCall = call != null,
                voiceMuted = call?.muted == true,
                voiceDeafened = call?.deafened == true,
                isSelf = isSelf,
                avatar = FakeMedia.avatarOf(seat.pubkey),
                can = if (seat.bot) {
                    MemberAbilities()
                } else {
                    MemberAbilities(
                        kick = !protected && (iOwn || Perm.Kick in seed.perms),
                        ban = !protected && (iOwn || Perm.Ban in seed.perms),
                        roles = (iOwn || Perm.ManageRoles in seed.perms) && (!protected || iOwn),
                        disconnect = !protected && (iOwn || Perm.Disconnect in seed.perms),
                        adjustXp = iOwn,
                    )
                },
            )
        }
    }

    private fun publishVoice() {
        val mine = me()?.pubkey
        val myChannel = seated.firstOrNull { it.pubkey == mine }?.channelId
        val inCall = voice.value.phase == VoicePhase.Connected
        occupantsFlow.value = seated.map { s ->
            val same = inCall && s.channelId == myChannel
            val guild = guildSeeds.firstOrNull { seed -> channelStore.any { it.id == s.channelId && it.guildId == seed.id } }
            val owner = guild?.owner ?: mine
            val mayDisconnect = guild != null && (owner == mine || Perm.Disconnect in guild.perms)
            VoiceOccupant(
                channelId = s.channelId,
                pubkey = s.pubkey,
                name = nameOf(s.pubkey),
                isSelf = s.pubkey == mine,
                speaking = same && s.speaking && s.pubkey !in localMutes,
                muted = s.muted,
                deafened = s.deafened,
                camera = s.camera,
                sharing = s.sharing,
                watchingScreen = s.pubkey in watchingScreen,
                watchingCamera = s.pubkey in watchingCamera,
                locallyMuted = s.pubkey in localMutes,
                volume = volumes[s.pubkey] ?: 100,
                recentSound = s.sound,
                signal = if (same) SIGNALS[s.pubkey.hashCode().mod(SIGNALS.size)] else null,
                avatar = FakeMedia.avatarOf(s.pubkey),
                canDisconnect = mayDisconnect && s.pubkey != mine && s.pubkey != owner,
                stats = if (same) statsFor(s.pubkey, s.pubkey == mine) else null,
            )
        }
        val v = voice.value
        if (v.channelId != null) voice.value = v.copy(connected = seated.count { it.channelId == v.channelId })
        publishMembers()
    }

    /** Believable numbers that differ per person and drift a little with the clock; one voice has none yet. */
    private fun statsFor(pubkey: String, self: Boolean): TrackStats {
        val seed = pubkey.hashCode().mod(7)
        val tick = (System.currentTimeMillis() / 2_000).mod(5)
        val name = nameOf(pubkey)
        return when {
            self -> TrackStats.Outbound(name, bitrateKbps = 58 + tick, packetsPerSec = 50, targetKbps = voice.value.bitrateKbps, lossPct = null)
            seed == 6 -> TrackStats.Unavailable(name)
            else -> TrackStats.Inbound(
                name = name,
                lossPct = 0.4 * seed,
                recentLossPct = if (seed == 3) 2.6 else 0.2 * tick,
                discardedPackets = seed.toLong(),
                concealedPct = if (seed > 4) 1.2 else null,
                jitterMs = 8.0 + 3 * seed,
                bufferMs = 40.0 + 10 * tick,
                concealmentEvents = (seed * tick).toLong(),
            )
        }
    }

    private fun publishAccount() {
        val id = me() ?: run {
            accountFlow.value = null
            return
        }
        val guild = guildSeeds.firstOrNull { it.id == selectedGuild }
        val xp = seats[guild?.id]?.firstOrNull { it.pubkey == id.pubkey }?.xp ?: 0L
        accountFlow.value = MyAccount(id.pubkey, id.displayName, id.npub, progress(guild?.leveling ?: Leveling(), xp), id.avatar)
    }

    // The samples.

    private fun selfSeat(roles: List<String> = emptyList(), xp: Long = 0): Seat =
        Seat(me()?.pubkey.orEmpty(), Presence.Online, roles = roles, xp = xp)

    private fun loadFirst() {
        val night = "g-night"
        val books = "g-books"
        guildSeeds += GuildSeed(
            night, "Friday Game Night", people[0].pubkey, 0xFF8FB0FF,
            Leveling(memberSort = MemberSort.Role),
            setOf(Perm.ManageChannels, Perm.Kick, Perm.ManageRoles, Perm.Disconnect, Perm.Invite),
            public = true,
            liveEvent = "Catan night",
        )
        guildSeeds += GuildSeed(
            books, "Book Club", null, 0xFF6DBF6A,
            Leveling(
                memberSort = MemberSort.Rank,
                tiers = listOf(
                    LevelTier(50, "Reader", 0xFF8FB0FF, "📖"),
                    LevelTier(200, "Critic", null, "🖋️"),
                    LevelTier(600, "Librarian", 0xFFFFC46B, "🏛️"),
                ),
            ),
            emptySet(),
            public = false,
        )
        defaultGuild = night
        roleStore[night] = listOf(
            Role("$night/admin", "Admin", 0xFFE8776A, 0),
            Role("$night/mod", "Moderator", 0xFFB98CFF, 1),
            Role("$night/regular", "Regular", 0xFF6DBF6A, 2),
            Role("$night/owls", "Night owls", null, 3),
        )
        roleStore[books] = listOf(Role("$books/curator", "Curator", 0xFFFFC46B, 0), Role("$books/member", "Member", null, 1))
        val p = people
        seats[night] = mutableListOf(
            Seat(p[0].pubkey, Presence.Online, roles = listOf("$night/admin"), xp = 1240, status = "hosting tonight 🎲"),
            Seat(p[1].pubkey, Presence.Online, mobile = true, roles = listOf("$night/mod"), xp = 310),
            Seat(p[2].pubkey, Presence.Away, roles = listOf("$night/regular"), xp = 45),
            Seat(
                p[3].pubkey, Presence.Dnd, roles = listOf("$night/regular"), xp = 95,
                activity = ActivityInfo(ActivityKind.Playing, "Factorio", "Building a rail network", "Solo", System.currentTimeMillis() - 4_000_000),
            ),
            Seat(p[4].pubkey, Presence.Online, xp = 5),
            Seat(p[5].pubkey, Presence.Online, mobile = true, roles = listOf("$night/owls"), xp = 160),
            Seat(p[6].pubkey, Presence.Offline, roles = listOf("$night/regular"), xp = 12),
            Seat(p[7].pubkey, Presence.Offline, mobile = true),
            Seat(FakeChat.BOT_KEY, Presence.Online, bot = true),
            Seat(AGENT_KEY, Presence.Online, bot = true, agent = AgentLabel("Ollama", "llama3.1")),
            selfSeat(listOf("$night/mod"), 230),
        )
        seats[books] = mutableListOf(
            selfSeat(listOf("$books/curator"), 820),
            Seat(p[2].pubkey, Presence.Online, roles = listOf("$books/member"), xp = 640),
            Seat(p[8].pubkey, Presence.Online, mobile = true, roles = listOf("$books/member"), xp = 210),
            Seat(p[9].pubkey, Presence.Away, xp = 75, status = "reading Dune again"),
            Seat(p[0].pubkey, Presence.Online, xp = 20),
            Seat(p[6].pubkey, Presence.Offline, xp = 300),
            Seat(p[7].pubkey, Presence.Offline, mobile = true, xp = 0),
        )
        channelStore += sampleChannels(night).map { c ->
            when (c.name) {
                "general" -> c.copy(unread = true, mentions = 2)
                "planning" -> c.copy(unread = true, markdown = true)
                "Hangout" -> c.copy(topic = "Drop in any time")
                "Late night" -> c.copy(access = ChannelAccess(listOf("$night/owls"), emptyList()))
                "Later" -> c.copy(divider = DividerStyle.Centered)
                else -> c
            }
        } + Channel("$night/memes", night, "memes", ChannelKind.Text, null, 3, unread = true)
        channelStore += sampleChannels(books).map { if (it.name == "planning") it.copy(unread = true, mentions = 1) else it }
        mutedChannels += "$night/memes"
        seated += Seated("$night/voice", p[0].pubkey, speaking = true, sharing = true)
        seated += Seated("$night/voice", p[3].pubkey, muted = true)
        seated += Seated("$night/voice", p[4].pubkey, muted = true, deafened = true, camera = true)
        seated += Seated("$night/voice", p[5].pubkey, speaking = true, sound = "airhorn")
        seated += Seated("$night/late-night", p[1].pubkey, camera = true)
        volumes[p[3].pubkey] = 60
        localMutes += p[4].pubkey
    }

    private fun loadSecond() {
        val makers = "g-makers"
        guildSeeds += GuildSeed(makers, "Makers", people[4].pubkey, 0xFFB98CFF, Leveling(enabled = false), setOf(Perm.Invite), public = true)
        roleStore[makers] = listOf(Role("$makers/maker", "Maker", 0xFF8FB0FF, 0))
        seats[makers] = mutableListOf(
            Seat(people[4].pubkey, Presence.Online, roles = listOf("$makers/maker")),
            Seat(people[5].pubkey, Presence.Online, mobile = true),
            Seat(people[7].pubkey, Presence.Offline),
            Seat(FakeChat.BOT_KEY, Presence.Online, bot = true),
            selfSeat(),
        )
        channelStore += sampleChannels(makers)
        seated += Seated("$makers/voice", people[5].pubkey, speaking = true)
    }

    private fun loadAdHoc() {
        loadAdHocNamed("Guild")
    }

    private fun sampleDms(): List<DmRow> = listOf(
        DmRow("dm-" + people[0].pubkey.take(8), people[0].pubkey, people[0].name, unread = 2, muted = false, avatar = FakeMedia.avatarOf(people[0].pubkey)),
        DmRow("dm-" + people[2].pubkey.take(8), people[2].pubkey, people[2].name, unread = 0, muted = true, avatar = FakeMedia.avatarOf(people[2].pubkey)),
        DmRow("dm-" + people[9].pubkey.take(8), people[9].pubkey, people[9].name, unread = 0, muted = false, avatar = FakeMedia.avatarOf(people[9].pubkey)),
    )

    companion object {
        val AGENT_KEY = "a9e7" + "11".repeat(30)

        val SIGNALS = listOf(VoiceSignal.Excellent, VoiceSignal.Good, VoiceSignal.Poor, VoiceSignal.Lost, VoiceSignal.Unknown)

        val BIOS = mapOf(
            "5b" to "Board games, bad puns, good coffee.",
            "54" to "Reading my way through the 1970s.\nAsk me about Le Guin.",
        )

        fun sampleChannels(guildId: String): List<Channel> = listOf(
            Channel("$guildId/lobby", guildId, "Lobby", ChannelKind.Divider, null, 0),
            Channel("$guildId/general", guildId, "general", ChannelKind.Text, "Say hello", 1),
            Channel("$guildId/clips", guildId, "clips", ChannelKind.Text, null, 2, readOnly = true),
            Channel("$guildId/voice", guildId, "Hangout", ChannelKind.Voice, null, 4),
            Channel("$guildId/later", guildId, "Later", ChannelKind.Divider, null, 5),
            Channel("$guildId/planning", guildId, "planning", ChannelKind.Text, "Dates and places", 6),
            Channel("$guildId/late-night", guildId, "Late night", ChannelKind.Voice, null, 7),
        )
    }
}
