package com.gromi.app.core.mapping

import com.gromi.app.model.GuildTab
import com.gromi.app.model.HubFinish
import com.gromi.app.model.JoinGate
import com.gromi.app.model.LevelUpPost
import com.gromi.app.model.MemberSort
import com.gromi.app.model.Permission
import com.gromi.app.model.SoundUpload
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import com.gromi.app.ffi.AuditRow as FfiAuditRow
import com.gromi.app.ffi.BannedUser as FfiBannedUser
import com.gromi.app.ffi.CatalogEntry as FfiCatalogEntry
import com.gromi.app.ffi.DraftState as FfiDraftState
import com.gromi.app.ffi.EarningChannel as FfiEarningChannel
import com.gromi.app.ffi.GateChoice as FfiGateChoice
import com.gromi.app.ffi.GuildEmojiRow as FfiGuildEmojiRow
import com.gromi.app.ffi.GuildHub as FfiGuildHub
import com.gromi.app.ffi.GuildInvite as FfiGuildInvite
import com.gromi.app.ffi.GuildSettings as FfiGuildSettings
import com.gromi.app.ffi.GuildSettingsDraft as FfiGuildSettingsDraft
import com.gromi.app.ffi.GuildTab as FfiGuildTab
import com.gromi.app.ffi.HubFinish as FfiHubFinish
import com.gromi.app.ffi.JoinGate as FfiJoinGate
import com.gromi.app.ffi.LevelUpPost as FfiLevelUpPost
import com.gromi.app.ffi.LevelingDraft as FfiLevelingDraft
import com.gromi.app.ffi.MemberSort as FfiMemberSort
import com.gromi.app.ffi.Permission as FfiPermission
import com.gromi.app.ffi.PermissionChoice as FfiPermissionChoice
import com.gromi.app.ffi.RoleRow as FfiRoleRow
import com.gromi.app.ffi.SettingsAbilities as FfiSettingsAbilities
import com.gromi.app.ffi.SettingsLimits as FfiSettingsLimits
import com.gromi.app.ffi.SoundRow as FfiSoundRow
import com.gromi.app.ffi.StagedSound as FfiStagedSound
import com.gromi.app.ffi.TabInfo as FfiTabInfo
import com.gromi.app.ffi.TierDraft as FfiTierDraft

class GuildAdminMappingTest {
    private val draft = FfiGuildSettingsDraft(
        name = "Makers",
        description = "We build things",
        icon = "media:${"a".repeat(64)}.png",
        banner = null,
        `private` = true,
        retention = "30",
        gate = FfiJoinGate.RULES,
        rules = "Be kind",
        leveling = FfiLevelingDraft(
            enabled = true,
            perMessage = 5u,
            perReaction = 1u,
            perVoiceMinute = 2u,
            cooldownSecs = 60u,
            channels = listOf("c1"),
            tiers = listOf(FfiTierDraft(100uL, "Regular", "#ffcc00", "⭐")),
            memberSort = FfiMemberSort.LEVEL,
            levelUpPost = FfiLevelUpPost.Channel("c1"),
            levelUpMessage = "GG {user}",
        ),
        panicMode = false,
    )

    @Test
    fun anInviteAndTheHubAreTheCoresRecords() {
        val invite = guildInvite(
            FfiGuildInvite("g1", "Makers", null, emptyList(), selfHosted = true, `public` = false, message = null, canInvite = true, canRotate = false),
        )
        assertNull(invite.code)
        assertTrue(invite.selfHosted && invite.canInvite && !invite.canRotate)
        val hub = guildHub(
            FfiGuildHub(
                ready = true, mayCreate = false, busy = false, error = "No confirmation", finished = FfiHubFinish.RULES,
                catalog = listOf(FfiCatalogEntry("g2", "Chess", null, 41u)), catalogLoading = false, catalogLoaded = true,
                hasMore = true, nameMaxChars = 64u,
            ),
        )
        assertEquals(HubFinish.Rules, hub.finished)
        assertEquals(41, hub.catalog.single().memberCount)
        assertEquals(64, hub.nameMaxChars)
    }

    @Test
    fun theDraftGoesToTheCoreAndBackUnchanged() {
        val mapped = guildSettingsDraft(draft)
        assertEquals(JoinGate.Rules, mapped.gate)
        assertEquals(MemberSort.Level, mapped.leveling.memberSort)
        assertEquals(100L, mapped.leveling.tiers.single().xp)
        assertEquals(LevelUpPost.Channel("c1"), mapped.leveling.levelUpPost)
        assertTrue(mapped.`private`)
        assertEquals(draft, ffiGuildSettingsDraft(mapped))
    }

    @Test
    fun everyEnumMapsBothWays() {
        for (p in Permission.entries) assertEquals(p, permission(ffiPermission(p)))
        for (p in FfiPermission.entries) assertEquals(p, ffiPermission(permission(p)))
        for (g in JoinGate.entries) assertEquals(g, joinGate(ffiJoinGate(g)))
        for (s in MemberSort.entries) assertEquals(s, memberSort(ffiMemberSort(s)))
        assertEquals(GuildTab.entries - GuildTab.Files, FfiGuildTab.entries.map(::guildTab))
    }

    @Test
    fun theSnapshotCarriesEveryTabAndTheSoundLimitAsTheHintWritesIt() {
        val limits = FfiSettingsLimits(
            nameChars = 100u, descriptionChars = 1000u, rulesChars = 2000u, retentionCap = null, maxXpPerAction = 50u,
            maxCooldownSecs = 3600u, maxTiers = 20u, tierNameChars = 32u, levelUpMessageChars = 200u, roleNameChars = 32u, maxEmojis = 100u,
            emojiBytes = 262_144uL, shortcodeChars = 32u, maxSounds = 48u, soundBytes = 524_288uL, soundMillis = 5_500u,
            soundSecsText = "5.5", soundNameChars = 32u,
        )
        val settings = guildSettings(
            FfiGuildSettings(
                guildId = "g1",
                name = "Makers",
                tabs = listOf(FfiTabInfo(FfiGuildTab.SOUNDBOARD, "Soundboard", "Sounds")),
                can = FfiSettingsAbilities(manage = true, roles = false, emojis = true, sounds = true, ban = false, owner = false),
                draft = draft,
                limits = limits,
                imageHelp = "PNG or JPEG",
                invite = "…",
                gates = listOf(FfiGateChoice(FfiJoinGate.POW, "Proof of work", "Slows bots")),
                retentionHint = "Blank keeps",
                bans = listOf(FfiBannedUser("ab", "spammer")),
                audit = listOf(FfiAuditRow(1_000L, "cd", "Ana", "Kicked", "Bo", "")),
                earningChannels = listOf(FfiEarningChannel("c1", "# general")),
                hiddenChannels = true,
                levelUpChannels = listOf(FfiEarningChannel("c1", "# general")),
                roles = listOf(FfiRoleRow("r1", "Mods", "#ff0000", 2u, listOf(FfiPermission.KICK_MEMBERS))),
                permissions = listOf(FfiPermissionChoice(FfiPermission.MANAGE_GUILD, "Manage guild", "", ownerOnly = true, locked = true)),
                memberSort = FfiMemberSort.RANK,
                emojis = listOf(FfiGuildEmojiRow("e1", "wave", "media:x", null)),
                sounds = listOf(FfiSoundRow("s1", "Airhorn", "🎺", "added by Ana", ready = true, favorite = true)),
                accent = null,
            ),
        )
        assertEquals(GuildTab.Soundboard, settings.tabs.single().tab)
        assertEquals("5.5", settings.limits.soundSecsText)
        assertEquals(5_500, settings.limits.soundMillis)
        assertNull(settings.limits.retentionCap)
        assertEquals(listOf(Permission.KickMembers), settings.roles.single().permissions)
        assertTrue(settings.permissions.single().locked)
        assertEquals(JoinGate.Pow, settings.gates.single().gate)
        assertTrue(settings.sounds.single().favorite)
        assertEquals(MemberSort.Rank, settings.memberSort)
        assertFalse(settings.can.roles)
    }

    @Test
    fun aStagedSoundIsKeyedForAddAndTheTabsWithEditsAreNamed() {
        val staged = stagedSound(FfiStagedSound(7uL, "boom", 1.5f))
        assertEquals(7L, staged.key)
        assertEquals(7uL, ffiSoundUpload(SoundUpload(staged.key, "Boom", null)).key)
        val state = draftState(FfiDraftState(dirty = true, nameEmpty = false, unsaved = listOf(FfiGuildTab.ACCESS)))
        assertEquals(listOf(GuildTab.Access), state.unsaved)
    }
}
