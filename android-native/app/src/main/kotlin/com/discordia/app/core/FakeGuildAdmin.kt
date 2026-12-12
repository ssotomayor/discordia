package com.discordia.app.core

import com.discordia.app.model.AuditRow
import com.discordia.app.model.BannedUser
import com.discordia.app.model.CatalogEntry
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.DraftState
import com.discordia.app.model.EarningChannel
import com.discordia.app.model.GateChoice
import com.discordia.app.model.Guild
import com.discordia.app.model.GuildEmojiRow
import com.discordia.app.model.GuildHub
import com.discordia.app.model.GuildInvite
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.HubFinish
import com.discordia.app.model.Identity
import com.discordia.app.model.JoinGate
import com.discordia.app.model.LevelTier
import com.discordia.app.model.Leveling
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.MemberSort
import com.discordia.app.model.Permission
import com.discordia.app.model.PermissionChoice
import com.discordia.app.model.Role
import com.discordia.app.model.RoleRow
import com.discordia.app.model.RulesPrompt
import com.discordia.app.model.SettingsAbilities
import com.discordia.app.model.SettingsLimits
import com.discordia.app.model.SoundRow
import com.discordia.app.model.SoundUpload
import com.discordia.app.model.StagedSound
import com.discordia.app.model.TabInfo
import com.discordia.app.model.TierDraft
import com.discordia.app.ui.guild.argbHex
import com.discordia.app.ui.guild.movedOrder
import com.discordia.app.ui.guild.soundName
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * [FakeCore]'s invites, Add guild and guild settings: every tab's data per guild, a Save that moves
 * the guild, a catalog that pages, and a staged sound that fails its check.
 */
internal class FakeGuildAdmin(
    private val scope: CoroutineScope,
    private val workspace: FakeWorkspace,
    private val blobs: FakeMedia,
    private val people: List<FakePerson>,
    private val me: () -> Identity?,
    private val operator: () -> Boolean,
    private val connection: StateFlow<ConnectionStatus>,
    private val addresses: () -> List<String>,
    private val onJoined: (String) -> Unit,
    private val askRules: (RulesPrompt, () -> Unit) -> Unit,
) {
    /** What a guild holds beyond the rail's [Guild]. */
    private class Admin(
        var description: String,
        var banner: String?,
        var inviteOnly: Boolean,
        var retention: Int?,
        var gate: JoinGate,
        var rules: String,
        var panic: Boolean,
        var leveling: LevelingDraft,
        val bans: MutableList<BannedUser>,
        val audit: MutableList<AuditRow>,
        val emojis: MutableList<GuildEmojiRow>,
        val sounds: MutableList<SoundRow>,
        var accent: String?,
        var invite: String?,
        val grants: MutableMap<String, List<Permission>>,
        var soundsReady: Boolean = false,
    )

    private class Staged(val key: Long, val guildId: String, val name: String, val secs: Float)

    private data class Hub(
        val busy: Boolean = false,
        val error: String? = null,
        val finished: HubFinish? = null,
        val loading: Boolean = false,
        val loaded: Boolean = false,
        val shown: Int = 0,
    )

    private val admins = HashMap<String, Admin>()
    private val favorites = HashSet<String>()
    private val revision = MutableStateFlow(0L)
    private val stagedFlow = MutableStateFlow<List<Staged>>(emptyList())
    private val hubState = MutableStateFlow(Hub())
    private var nextKey = 0L
    private var made = 0

    private fun bump() = revision.update { it + 1 }

    fun clear() {
        admins.clear()
        stagedFlow.value = emptyList()
        hubState.value = Hub()
        bump()
    }

    fun isFavorite(soundId: String): Boolean = soundId in favorites

    fun setFavorite(soundId: String, favorite: Boolean) {
        if (favorite) favorites += soundId else favorites -= soundId
        bump()
    }

    private fun <T> watch(initial: T, read: () -> T): StateFlow<T> =
        combine(revision, workspace.guilds, workspace.channels, connection) { _, _, _, _ -> read() }
            .stateIn(scope, SharingStarted.WhileSubscribed(), initial)

    // Invites.

    fun openInvite(guildId: String) {
        val admin = adminOf(guildId) ?: return
        if (admin.invite != null) return
        scope.launch {
            delay(CODE_FETCH)
            admin.invite = inviteCode(guildId, rotation = 0)
            bump()
        }
    }

    fun invite(guildId: String): StateFlow<GuildInvite?> = watch(inviteOf(guildId)) { inviteOf(guildId) }

    fun rotate(guildId: String) {
        val admin = adminOf(guildId) ?: return
        admin.invite = inviteCode(guildId, rotation = ++made)
        bump()
    }

    private fun inviteOf(guildId: String): GuildInvite? {
        val guild = guildOf(guildId) ?: return null
        val code = adminOf(guildId)?.invite
        val reach = addresses()
        return GuildInvite(
            guildId = guildId,
            guildName = guild.name,
            code = code,
            addresses = reach,
            selfHosted = false,
            `public` = workspace.isPublic(guildId),
            message = reach.firstOrNull()?.let { address ->
                code?.let { "Join ${guild.name} on Discordia:\n1. Add the server: $address\n2. Join the guild with the invite code: $it" }
            },
            canInvite = guild.can.invite,
            canRotate = guild.can.manageGuild,
        )
    }

    // Add guild.

    fun openHub() {
        hubState.value = Hub()
    }

    fun hub(filter: String): StateFlow<GuildHub> = combine(hubState, workspace.guilds, connection) { state, guilds, status ->
        hubOf(state, guilds, status, filter)
    }.stateIn(scope, SharingStarted.WhileSubscribed(), hubOf(hubState.value, workspace.guilds.value, connection.value, filter))

    private fun hubOf(state: Hub, guilds: List<Guild>, status: ConnectionStatus, filter: String): GuildHub {
        val available = CATALOG.filter { entry -> guilds.none { it.id == entry.id } }
        val needle = filter.trim().lowercase()
        return GuildHub(
            ready = status == ConnectionStatus.Ready,
            mayCreate = operator(),
            busy = state.busy,
            error = state.error,
            finished = state.finished,
            catalog = available.take(state.shown).filter { needle.isEmpty() || needle in it.name.lowercase() }
                .map { CatalogEntry(it.id, it.name, it.icon, it.members) },
            catalogLoading = state.loading,
            catalogLoaded = state.loaded,
            hasMore = available.size > state.shown,
            nameMaxChars = GUILD_NAME_CHARS,
        )
    }

    private fun hubFailed(message: String): Result<Unit> {
        hubState.update { it.copy(error = message) }
        return Result.failure(CoreError(message))
    }

    /** `hub_begin`: refused while another waits, and only against a live server. */
    private fun begin(): Result<Boolean> {
        if (hubState.value.busy) return Result.success(false)
        if (connection.value != ConnectionStatus.Ready) return hubFailed(CONNECT_FIRST).map { false }
        hubState.update { it.copy(busy = true, error = null) }
        return Result.success(true)
    }

    fun create(name: String): Result<Unit> {
        val value = soundName(name, GUILD_NAME_CHARS) ?: return hubFailed("guild name must be 1..=$GUILD_NAME_CHARS chars")
        if (!begin().getOrElse { return Result.failure(it) }) return Result.success(Unit)
        scope.launch {
            delay(REQUEST)
            val id = "g-made-${++made}"
            workspace.addGuild(id, value, owner = null, listed = true)
            finish(HubFinish.Joined)
            onJoined(id)
        }
        return Result.success(Unit)
    }

    fun join(guildId: String): Result<Unit> {
        val entry = CATALOG.firstOrNull { it.id == guildId } ?: return Result.success(Unit)
        if (!begin().getOrElse { return Result.failure(it) }) return Result.success(Unit)
        scope.launch {
            delay(REQUEST)
            arrive(entry)
        }
        return Result.success(Unit)
    }

    fun joinByInvite(code: String): Result<Unit> {
        val typed = code.trim()
        if (typed.isEmpty()) return Result.success(Unit)
        if (!begin().getOrElse { return Result.failure(it) }) return Result.success(Unit)
        scope.launch {
            delay(REQUEST)
            val held = admins.entries.firstOrNull { it.value.invite == typed }?.key
            val listed = INVITES[typed]?.let { id -> (CATALOG + UNLISTED).firstOrNull { it.id == id } }
            when {
                held != null -> {
                    finish(HubFinish.Joined)
                    onJoined(held)
                }
                listed != null -> arrive(listed)
                else -> hubState.update { it.copy(busy = false, error = "unknown or expired invite code") }
            }
        }
        return Result.success(Unit)
    }

    fun browse(more: Boolean): Result<Unit> {
        val state = hubState.value
        if (state.loading || state.busy) return Result.success(Unit)
        if (connection.value != ConnectionStatus.Ready) return hubFailed("Reconnect to browse this host's guilds.")
        hubState.update { it.copy(loading = true, error = null) }
        scope.launch {
            delay(CATALOG_PAGE)
            hubState.update { it.copy(loading = false, loaded = true, shown = if (more) it.shown + PAGE else PAGE) }
        }
        return Result.success(Unit)
    }

    /** A gated guild hands over to the rules prompt, which joins on Accept. */
    private fun arrive(entry: Listed) {
        val join = {
            workspace.addGuild(entry.id, entry.name, owner = people[entry.owner].pubkey, listed = entry in CATALOG)
            onJoined(entry.id)
        }
        val rules = entry.rules
        if (rules == null) {
            join()
            finish(HubFinish.Joined)
        } else {
            askRules(RulesPrompt(entry.name, rules), join)
            finish(HubFinish.Rules)
        }
    }

    private fun finish(how: HubFinish) = hubState.update { it.copy(busy = false, finished = how) }

    // Guild settings.

    fun openSettings(guildId: String) {
        openInvite(guildId)
        val admin = adminOf(guildId) ?: return
        if (admin.soundsReady) return
        scope.launch {
            delay(SOUNDS_FETCH)
            admin.soundsReady = true
            bump()
        }
    }

    fun settings(guildId: String): StateFlow<GuildSettings?> = watch(settingsOf(guildId)) { settingsOf(guildId) }

    fun changes(guildId: String, draft: GuildSettingsDraft): Result<DraftState> {
        val held = settingsOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val moved = draftChanges(held.draft, draft)
        return Result.success(DraftState(moved.dirty, moved.nameEmpty, held.tabs.map { it.tab }.filter(moved::unsaved)))
    }

    fun save(guildId: String, draft: GuildSettingsDraft): Result<Unit> {
        val held = settingsOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val moved = draftChanges(held.draft, draft)
        if (moved.nameEmpty) return Result.failure(CoreError("A guild needs a name."))
        if (moved.profile) {
            admin.description = draft.description.trim()
            admin.banner = draft.banner
            workspace.setProfile(guildId, draft.name.trim(), draft.icon)
        }
        if (moved.visibility) {
            admin.inviteOnly = draft.`private`
            workspace.setPublic(guildId, !draft.`private`)
        }
        if (moved.retention) admin.retention = retentionDays(draft.retention)
        if (moved.gate) {
            admin.gate = draft.gate
            admin.rules = draft.rules.trim()
        }
        if (moved.panic) {
            admin.panic = draft.panicMode
            record(admin, "set_panic_mode", "", draft.panicMode.toString())
        }
        if (moved.leveling) storeLeveling(guildId, admin, sanitizeLeveling(draft.leveling))
        bump()
        return Result.success(Unit)
    }

    fun setMemberSort(guildId: String, sort: MemberSort) {
        val admin = adminOf(guildId) ?: return
        storeLeveling(guildId, admin, admin.leveling.copy(memberSort = sort))
        bump()
    }

    private fun storeLeveling(guildId: String, admin: Admin, draft: LevelingDraft) {
        admin.leveling = draft
        val tiers = draft.tiers.map { LevelTier(it.xp, it.name, it.color?.let(::argbOf), it.emoji) }
        workspace.setLeveling(guildId, Leveling(draft.enabled, tiers, draft.memberSort))
    }

    fun unban(guildId: String, pubkey: String) {
        val admin = adminOf(guildId) ?: return
        if (admin.bans.removeAll { it.pubkey == pubkey }) record(admin, "unban", pubkey, "")
        bump()
    }

    fun saveRole(guildId: String, roleId: String?, name: String, color: String?, permissions: List<Permission>): Result<Unit> {
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return Result.failure(CoreError("Give it a name."))
        val roles = workspace.rolesOf(guildId)
        val argb = color?.let(::argbOf)
        val id = roleId ?: "$guildId/role-${++made}"
        val next = if (roleId == null) {
            roles + Role(id, trimmed, argb, roles.size)
        } else {
            roles.map { if (it.id == roleId) it.copy(name = trimmed, color = argb) else it }
        }
        admin.grants[id] = permissions.distinct()
        workspace.setRoles(guildId, next)
        bump()
        return Result.success(Unit)
    }

    fun deleteRole(guildId: String, roleId: String) {
        val admin = adminOf(guildId) ?: return
        admin.grants.remove(roleId)
        val kept = workspace.rolesOf(guildId).filter { it.id != roleId }
        workspace.setRoles(guildId, kept.mapIndexed { i, role -> role.copy(position = i) })
        bump()
    }

    fun moveRole(guildId: String, roleId: String, targetId: String) {
        val roles = workspace.rolesOf(guildId)
        val order = movedOrder(roles.map { it.id }, roleId, targetId) ?: return
        workspace.setRoles(guildId, order.mapIndexedNotNull { i, id -> roles.firstOrNull { it.id == id }?.copy(position = i) })
        bump()
    }

    suspend fun addEmoji(guildId: String, shortcode: String, path: String): Result<Unit> {
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val bytes = withContext(Dispatchers.IO) { runCatching { File(path).readBytes() }.getOrNull() }
            ?: return Result.failure(CoreError("Couldn't read that file."))
        if (bytes.size > EMOJI_BYTES) return Result.failure(CoreError("That image is over 256 KB."))
        val code = emojiCode(shortcode) ?: return Result.failure(CoreError(BAD_SHORTCODE))
        val extension = if (bytes.size >= 4 && bytes.copyOfRange(0, 4).decodeToString() == "GIF8") "gif" else "png"
        admin.emojis += GuildEmojiRow("$guildId/emoji-${++made}", code, blobs.store(bytes, extension), addedByMe())
        bump()
        return Result.success(Unit)
    }

    fun renameEmoji(guildId: String, emojiId: String, shortcode: String): Result<Unit> {
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val code = emojiCode(shortcode) ?: return Result.failure(CoreError(BAD_SHORTCODE))
        admin.emojis.replaceAll { if (it.id == emojiId) it.copy(shortcode = code) else it }
        bump()
        return Result.success(Unit)
    }

    fun deleteEmoji(guildId: String, emojiId: String) {
        adminOf(guildId)?.emojis?.removeAll { it.id == emojiId }
        bump()
    }

    /** Not decoded here: the size, the extension, and a name with "long" in it stand in for `checked`. */
    suspend fun stageSound(guildId: String, path: String): Result<StagedSound> {
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val file = File(path)
        val skipped = { why: String -> Result.failure<StagedSound>(CoreError("Skipped ${file.name}: $why.")) }
        val waiting = stagedFlow.value.count { it.guildId == guildId }
        if (MAX_SOUNDS - admin.sounds.size - waiting <= 0) return skipped("no room left")
        val size = withContext(Dispatchers.IO) { if (file.isFile) file.length() else -1L }
        if (size < 0) return skipped("couldn't read it")
        if (size > SOUND_BYTES) return skipped("over ${SOUND_BYTES / 1024} KB")
        if (file.extension.lowercase() !in AUDIO) return skipped("not an MP3, OGG or WAV file")
        if ("long" in file.nameWithoutExtension.lowercase()) return skipped("longer than 5.5 seconds")
        val secs = (0.6f + size / 60_000f).coerceAtMost(5.4f)
        val held = Staged(nextKey++, guildId, file.nameWithoutExtension.take(SOUND_NAME_CHARS), secs)
        stagedFlow.update { it + held }
        return Result.success(StagedSound(held.key, held.name, held.secs))
    }

    fun staged(guildId: String): StateFlow<List<StagedSound>> =
        stagedFlow.map { list -> list.filter { it.guildId == guildId }.map { StagedSound(it.key, it.name, it.secs) } }
            .stateIn(scope, SharingStarted.WhileSubscribed(), stagedFlow.value.filter { it.guildId == guildId }.map { StagedSound(it.key, it.name, it.secs) })

    fun discard(key: Long) = stagedFlow.update { list -> list.filterNot { it.key == key } }

    fun addSounds(guildId: String, sounds: List<SoundUpload>): Result<Unit> {
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val held = sounds.filter { upload -> stagedFlow.value.any { it.key == upload.key && it.guildId == guildId } }
        val named = held.map { upload ->
            val name = soundName(upload.name, SOUND_NAME_CHARS)
                ?: return Result.failure(CoreError("Name every sound in 1-$SOUND_NAME_CHARS characters."))
            upload.copy(name = name)
        }
        val room = MAX_SOUNDS - admin.sounds.size
        if (named.size > room) return Result.failure(CoreError("Only $room more can be added here."))
        scope.launch {
            named.forEachIndexed { i, upload ->
                if (i > 0) delay(UPLOAD_SPACING)
                admin.sounds += SoundRow("$guildId/sound-${++made}", upload.name, upload.emoji, addedByMe(), ready = true, favorite = false)
                discard(upload.key)
                bump()
            }
        }
        return Result.success(Unit)
    }

    fun renameSound(guildId: String, soundId: String, name: String): Result<Unit> {
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val clean = soundName(name, SOUND_NAME_CHARS) ?: return Result.failure(CoreError("sound name must be 1..=$SOUND_NAME_CHARS chars"))
        admin.sounds.replaceAll { if (it.id == soundId) it.copy(name = clean) else it }
        bump()
        return Result.success(Unit)
    }

    fun setSoundEmoji(guildId: String, soundId: String, emoji: String?) {
        adminOf(guildId)?.sounds?.replaceAll { if (it.id == soundId) it.copy(emoji = emoji) else it }
        bump()
    }

    fun deleteSound(guildId: String, soundId: String) {
        adminOf(guildId)?.sounds?.removeAll { it.id == soundId }
        bump()
    }

    fun setAccent(guildId: String, hex: String?): Result<Unit> {
        val admin = adminOf(guildId) ?: return Result.failure(CoreError(NO_GUILD))
        val accent = hex?.let { raw -> raw.lowercase().takeIf { it.length == 7 && it.startsWith("#") && argbOf(it) != null } }
        if (hex != null && accent == null) return Result.failure(CoreError("Enter a colour as six hex digits."))
        if (accent == admin.accent || guildOf(guildId)?.can?.manageGuild != true) return Result.success(Unit)
        admin.accent = accent
        workspace.setAccent(guildId, accent?.let(::argbOf))
        bump()
        return Result.success(Unit)
    }

    // The snapshot.

    private fun guildOf(guildId: String): Guild? = workspace.guilds.value.firstOrNull { it.id == guildId }

    private fun abilitiesOf(guild: Guild): SettingsAbilities = SettingsAbilities(
        manage = guild.can.manageGuild,
        roles = guild.can.manageRoles,
        emojis = guild.can.manageGuild,
        sounds = guild.can.manageGuild,
        ban = workspace.canBan(guild.id),
        owner = guild.can.owner,
    )

    private fun savedDraft(guild: Guild, admin: Admin): GuildSettingsDraft = GuildSettingsDraft(
        name = guild.name,
        description = admin.description,
        icon = guild.iconImage,
        banner = admin.banner,
        `private` = admin.inviteOnly,
        retention = (admin.retention?.coerceAtMost(RETENTION_CAP) ?: RETENTION_CAP).toString(),
        gate = admin.gate,
        rules = admin.rules,
        leveling = admin.leveling,
        panicMode = admin.panic,
    )

    private fun settingsOf(guildId: String): GuildSettings? {
        val guild = guildOf(guildId) ?: return null
        val admin = adminOf(guildId) ?: return null
        val can = abilitiesOf(guild)
        val here = workspace.channels.value.filter { it.guildId == guildId }
        return GuildSettings(
            guildId = guildId,
            name = guild.name,
            tabs = settingsTabs(can).map { tab -> HEADINGS.getValue(tab).let { TabInfo(tab, it.first, it.second) } },
            can = can,
            draft = savedDraft(guild, admin),
            limits = LIMITS,
            imageHelp = "Icon: square works best. Banner: wide (about 4:1). $IMAGE_HELP",
            invite = admin.invite,
            gates = GATES,
            retentionHint = "Messages older than this are deleted (hourly sweep). This server keeps them at most $RETENTION_CAP days, which also applies when blank.",
            bans = admin.bans.toList(),
            audit = admin.audit.asReversed().take(AUDIT_SHOWN),
            earningChannels = here.filter { !it.kind.isDivider && it.access == null }
                .sortedWith(compareBy({ it.position }, { it.name }))
                .map { EarningChannel(it.id, (if (it.kind == ChannelKind.Voice) "🔊 " else "# ") + it.name) },
            hiddenChannels = here.any { it.access != null && !it.kind.isDivider },
            levelUpChannels = here.filter { it.kind == ChannelKind.Text }
                .sortedWith(compareBy({ it.position }, { it.name }))
                .map { EarningChannel(it.id, "# " + it.name) },
            roles = workspace.rolesOf(guildId).map { role ->
                RoleRow(role.id, role.name, role.color?.let(::argbHex), role.position, admin.grants[role.id].orEmpty())
            },
            permissions = GRANTABLE.map { permission ->
                val ownerOnly = permission == Permission.ManageRoles || permission == Permission.ManageGuild
                val (label, description) = PERMISSION_TEXT.getValue(permission)
                PermissionChoice(permission, label, description, ownerOnly, locked = ownerOnly && !can.owner)
            },
            memberSort = guild.leveling.memberSort,
            emojis = admin.emojis.toList(),
            sounds = admin.sounds.map { it.copy(ready = admin.soundsReady || it.ready, favorite = it.id in favorites) },
            accent = admin.accent,
        )
    }

    private fun adminOf(guildId: String): Admin? {
        admins[guildId]?.let { return it }
        val guild = guildOf(guildId) ?: return null
        val sample = guildId == "g-books"
        val roles = workspace.rolesOf(guildId)
        return Admin(
            description = if (sample) "Monthly reads, spoiler-free until the meeting." else "",
            banner = FakeMedia.sentinel("guild-banner:$guildId", "jpg").takeIf { sample },
            inviteOnly = !workspace.isPublic(guildId),
            retention = 90.takeIf { sample },
            gate = if (sample) JoinGate.Rules else JoinGate.Open,
            rules = if (sample) "1. No spoilers outside #planning.\n2. Be kind about other people's taste." else "",
            panic = false,
            leveling = LevelingDraft(
                enabled = guild.leveling.enabled,
                perMessage = 5,
                perReaction = 1,
                perVoiceMinute = 2,
                cooldownSecs = 60,
                channels = emptyList(),
                tiers = guild.leveling.tiers.map { TierDraft(it.xp, it.name, it.color?.let(::argbHex), it.emoji) },
                memberSort = guild.leveling.memberSort,
            ),
            bans = if (sample) mutableListOf(BannedUser(BANNED_KEY, "spambot3000")) else mutableListOf(),
            audit = sampleAudit(guildId),
            emojis = FakeChat.EMOJI.mapIndexed { i, emoji ->
                GuildEmojiRow("$guildId/emoji-$i", emoji.shortcode, emoji.media, if (i == 0) "added by ${people[0].name} · 2026-08-14" else null)
            }.toMutableList(),
            sounds = SOUNDS.mapIndexed { i, (name, emoji) ->
                SoundRow("$guildId/sound-$i", name, emoji, if (i < 2) "added by ${people[2].name} · 2026-09-02" else null, ready = i != 2, favorite = false)
            }.toMutableList(),
            accent = guild.accent?.let(::argbHex),
            invite = null,
            grants = roles.associate { role -> role.id to sampleGrants(role.position) }.toMutableMap(),
        ).also { admins[guildId] = it }
    }

    private fun sampleAudit(guildId: String): MutableList<AuditRow> {
        if (guildId !in SAMPLED) return mutableListOf()
        val start = System.currentTimeMillis() - 6 * DAY
        val actor = people[0]
        return mutableListOf(
            AuditRow(start, actor.pubkey, actor.name, "kick", people[7].pubkey, ""),
            AuditRow(start + DAY, actor.pubkey, actor.name, "ban", BANNED_KEY, ""),
            AuditRow(start + 2 * DAY, actor.pubkey, actor.name, "channel_access", "Late night", "roles: Night owls"),
            AuditRow(start + 3 * DAY, people[1].pubkey, people[1].name, "disconnect_voice", people[4].pubkey, ""),
        )
    }

    private fun record(admin: Admin, action: String, target: String, detail: String) {
        val mine = me() ?: return
        admin.audit += AuditRow(System.currentTimeMillis(), mine.pubkey, mine.displayName, action, target, detail)
    }

    private fun addedByMe(): String {
        val day = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(Date())
        return "added by ${me()?.displayName.orEmpty()} · $day"
    }

    /** A code that reads as `CreateInvite` would answer, changing with each Rotate. */
    private fun inviteCode(guildId: String, rotation: Int): String {
        val words = listOf("amber", "birch", "cedar", "delta", "ember", "fjord", "grove", "heron")
        val seed = (guildId.hashCode() + rotation * 31).mod(words.size)
        return "${words[seed]}-${words[(seed + 3).mod(words.size)]}-${(guildId.hashCode() + rotation).mod(90) + 10}"
    }

    /** A catalog entry, or a guild only an invite reaches; [owner] indexes the fake's people. */
    private data class Listed(val id: String, val name: String, val icon: String?, val members: Int, val owner: Int, val rules: String? = null)

    companion object {
        const val CODE_FETCH = 600L
        const val SOUNDS_FETCH = 1_200L
        const val REQUEST = 900L
        const val CATALOG_PAGE = 700L
        const val UPLOAD_SPACING = 400L
        const val DAY = 86_400_000L
        const val PAGE = 4
        const val AUDIT_SHOWN = 50
        const val GUILD_NAME_CHARS = 64
        const val EMOJI_BYTES = 256_000
        const val MAX_SOUNDS = 48
        const val SOUND_BYTES = 512L * 1024
        const val SOUND_NAME_CHARS = 32
        const val RETENTION_CAP = 365
        const val CONNECT_FIRST = "Connect to a server first."
        const val NO_GUILD = "That guild is not here."
        const val IMAGE_HELP = "PNG, JPEG, GIF or WebP. Originals: avatars up to 8 MB, banners up to 10 MB. Up to 2 MiB once cropped."
        val BANNED_KEY = "e1" + "9c".repeat(31)
        val AUDIO = setOf("mp3", "ogg", "oga", "opus", "wav")
        val SAMPLED = setOf("g-night", "g-books", "g-makers")

        val LIMITS = SettingsLimits(
            nameChars = GUILD_NAME_CHARS,
            descriptionChars = 280,
            rulesChars = 1000,
            retentionCap = RETENTION_CAP,
            maxXpPerAction = MAX_XP_PER_ACTION,
            maxCooldownSecs = MAX_XP_COOLDOWN,
            maxTiers = MAX_TIERS,
            tierNameChars = MAX_TIER_NAME,
            levelUpMessageChars = MAX_LEVEL_UP_MESSAGE,
            roleNameChars = 32,
            maxEmojis = 100,
            emojiBytes = EMOJI_BYTES.toLong(),
            shortcodeChars = MAX_SHORTCODE,
            maxSounds = MAX_SOUNDS,
            soundBytes = SOUND_BYTES,
            soundMillis = 5_500,
            soundSecsText = "5.5",
            soundNameChars = SOUND_NAME_CHARS,
        )

        val HEADINGS = mapOf(
            GuildTab.Overview to ("Overview" to "The name, description and pictures members see."),
            GuildTab.Access to ("Access" to "Who can find this guild, and how people get in."),
            GuildTab.Moderation to ("Moderation" to "How long messages are kept, who is banned, and what moderators did."),
            GuildTab.Leveling to ("Leveling" to "What earns experience here, and what the ranks are called."),
            GuildTab.Roles to ("Roles" to "The order of roles and what each may do. Everything here applies at once — not with Save changes."),
            GuildTab.Emoji to ("Emoji" to "Custom emoji members type as :name:."),
            GuildTab.Soundboard to ("Soundboard" to "Sounds anyone in a voice channel here can play to it."),
        )

        val GATES = listOf(
            GateChoice(JoinGate.Open, "join freely", "Anyone can join instantly."),
            GateChoice(JoinGate.Rules, "accept rules", "Members see the rules and must accept before joining."),
            GateChoice(JoinGate.Pow, "solve a challenge", "Members' devices solve a proof-of-work — slows automated raids."),
        )

        /** `Permission::on_roles`: everyone already sends, reads history and reacts. */
        val GRANTABLE = Permission.entries.filter {
            it != Permission.SendMessages && it != Permission.ReadMessageHistory && it != Permission.AddReactions
        }

        val PERMISSION_TEXT = mapOf(
            Permission.SendMessages to ("Send messages" to "Post messages, upload files and send stickers."),
            Permission.ReadMessageHistory to ("Read message history" to "Read and search past messages."),
            Permission.AddReactions to ("Add reactions" to "React to messages."),
            Permission.ManageChannels to ("Manage channels" to "Create, edit, reorder and delete channels, choose who sees each one, and see them all. Also posts in read-only channels and skips slowmode."),
            Permission.ManageMessages to ("Manage messages" to "Delete anyone's messages and pin them. Also posts in read-only channels and skips slowmode."),
            Permission.KickMembers to ("Kick members" to "Remove members; they can come back with an invite."),
            Permission.BanMembers to ("Ban members" to "Ban members so they can't come back, and lift bans."),
            Permission.ManageRoles to ("Manage roles" to "Create, edit and reorder roles, and give or take roles made only of permissions already held."),
            Permission.ManageGuild to ("Manage guild" to "Change the guild's profile, accent, access, panic mode, file limits, retention and leveling; read the audit log; manage soundboard sounds; install apps; make invites."),
            Permission.CreateInvite to ("Create invites" to "Make and replace the invite link."),
            Permission.ManageEmojis to ("Manage emojis & stickers" to "Add, rename and remove custom emoji and stickers."),
            Permission.DisconnectMembers to ("Disconnect from voice" to "Drop someone from a voice channel."),
            Permission.MoveMembers to ("Move voice members" to "Move someone to another voice channel."),
            Permission.ManageXp to ("Manage experience" to "Set or add to a member's level by hand."),
            Permission.MentionEveryone to ("Mention everyone" to "Notify everyone in a channel with @everyone."),
            Permission.ManageEvents to ("Manage events" to "Schedule, edit and cancel the community's events."),
        )

        fun sampleGrants(position: Int): List<Permission> = when (position) {
            0 -> listOf(Permission.ManageChannels, Permission.ManageMessages, Permission.KickMembers, Permission.BanMembers, Permission.ManageRoles)
            1 -> listOf(Permission.ManageMessages, Permission.KickMembers, Permission.DisconnectMembers)
            else -> emptyList()
        }

        val SOUNDS = listOf("airhorn" to "📯", "applause" to "👏", "drumroll" to "🥁", "sad trombone" to null, "tada" to ":party:")

        private val CATALOG = listOf(
            Listed("g-chess", "Chess Club", "♞", 42, 3),
            Listed("g-garden", "Garden Swap", null, 17, 5, rules = "1. Only swap what you grew.\n2. No pesticides on shared seed."),
            Listed("g-synth", "Synth Builders", "🎛", 128, 6),
            Listed("g-run", "Morning Runs", null, 9, 8),
            Listed("g-film", "Film Night", "🎬", 63, 1),
            Listed("g-lang", "Language Exchange", null, 210, 9),
            Listed("g-bake", "Sourdough Circle", "🍞", 31, 2),
        )

        private val UNLISTED = listOf(Listed("g-owls", "Night Owls Society", "🦉", 12, 4))

        /** Codes a friend might paste: one public guild with rules, one that Explore never lists. */
        val INVITES = mapOf("garden-gate-21" to "g-garden", "owl-hoot-77" to "g-owls")
    }
}

/** `#rrggbb` to opaque ARGB, or null when it is not one. */
internal fun argbOf(hex: String): Long? {
    val digits = hex.trim().removePrefix("#")
    if (digits.length != 6) return null
    return digits.toLongOrNull(16)?.let { it or 0xFF000000L }
}
