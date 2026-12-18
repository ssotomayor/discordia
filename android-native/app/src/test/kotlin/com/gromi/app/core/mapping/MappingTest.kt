package com.gromi.app.core.mapping

import com.gromi.app.model.CallOutcome
import com.gromi.app.model.CallPhase
import com.gromi.app.model.CallRecord
import com.gromi.app.model.ChannelKind
import com.gromi.app.model.Delivery
import com.gromi.app.model.DividerStyle
import com.gromi.app.model.DmImageStatus
import com.gromi.app.model.MemberSort
import com.gromi.app.model.MessageCard
import com.gromi.app.model.Node
import com.gromi.app.model.ServerReach
import com.gromi.app.model.VideoKind
import com.gromi.app.model.VoicePhase
import com.gromi.app.model.VoiceSignal
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import com.gromi.app.ffi.CallOutcome as FfiCallOutcome
import com.gromi.app.ffi.CallPhase as FfiCallPhase
import com.gromi.app.ffi.CallRecord as FfiCallRecord
import com.gromi.app.ffi.Channel as FfiChannel
import com.gromi.app.ffi.ChannelKind as FfiChannelKind
import com.gromi.app.ffi.ChatWindow as FfiChatWindow
import com.gromi.app.ffi.Delivery as FfiDelivery
import com.gromi.app.ffi.DividerStyle as FfiDividerStyle
import com.gromi.app.ffi.DmCall as FfiDmCall
import com.gromi.app.ffi.DmImage as FfiDmImage
import com.gromi.app.ffi.DmImageStatus as FfiDmImageStatus
import com.gromi.app.ffi.DmLast as FfiDmLast
import com.gromi.app.ffi.DmRow as FfiDmRow
import com.gromi.app.ffi.DmStanding as FfiDmStanding
import com.gromi.app.ffi.FlatNode as FfiFlatNode
import com.gromi.app.ffi.Guild as FfiGuild
import com.gromi.app.ffi.GuildAbilities as FfiGuildAbilities
import com.gromi.app.ffi.Health as FfiHealth
import com.gromi.app.ffi.ImageRef as FfiImageRef
import com.gromi.app.ffi.LevelTier as FfiLevelTier
import com.gromi.app.ffi.Leveling as FfiLeveling
import com.gromi.app.ffi.MemberSort as FfiMemberSort
import com.gromi.app.ffi.MessageCard as FfiMessageCard
import com.gromi.app.ffi.MessageRow as FfiMessageRow
import com.gromi.app.ffi.NodeKind as FfiNodeKind
import com.gromi.app.ffi.RailState as FfiRailState
import com.gromi.app.ffi.ReactionChip as FfiReactionChip
import com.gromi.app.ffi.ServerReach as FfiServerReach
import com.gromi.app.ffi.TrackStats as FfiTrackStats
import com.gromi.app.ffi.Video as FfiVideo
import com.gromi.app.ffi.VideoKind as FfiVideoKind
import com.gromi.app.ffi.VideoTile as FfiVideoTile
import com.gromi.app.ffi.Voice as FfiVoice
import com.gromi.app.ffi.VoiceOccupant as FfiVoiceOccupant
import com.gromi.app.ffi.VoicePhase as FfiVoicePhase

/** UniFFI's records are plain data classes: building one here never loads the core's library. */
class MappingTest {
    private fun messageRow(row: FfiMessageRow) = messageRow(row, emptyMap())

    @Test
    fun rowsAndQuotesShareAvatarsOnlyWithinTheirPage() {
        val first = row()
        val avatar = "data:image/png;base64," + "A".repeat(1024)
        val avatars = mapOf(first.authorPubkey to avatar)
        val quote = com.gromi.app.ffi.ReplyPreview("m1", first.authorPubkey, "Ana", 0L, "hi")
        val second = first.copy(id = "m2", authorPubkey = "other", reply = quote)
        val mapped = messageRow(second, avatars)
        assertNull(mapped.authorAvatar)
        assertTrue(messageRow(first, avatars).authorAvatar === mapped.reply?.authorAvatar)
        assertEquals(avatar, mapped.reply?.authorAvatar)
        assertNull(messageRow(first, emptyMap()).authorAvatar)
    }

    private fun row(
        content: String = "hi **there**",
        delivery: FfiDelivery? = null,
        dmImage: FfiDmImage? = null,
        mine: Boolean = false,
        call: FfiCallRecord? = null,
    ) = FfiMessageRow(
        id = "m1",
        channelId = "c1",
        authorPubkey = "ab".repeat(32),
        authorName = "Ana",
        nameColor = 0xFF112233L,
        rank = null,
        bot = false,
        createdAtMillis = 1_000L,
        editedAtMillis = null,
        content = content,
        nodes = listOf(
            FfiFlatNode(FfiNodeKind.TEXT, "hi ", null, null, null, 0u, 0u),
            FfiFlatNode(FfiNodeKind.BOLD, null, null, null, null, 2u, 1u),
            FfiFlatNode(FfiNodeKind.TEXT, "there", null, null, null, 0u, 0u),
        ),
        roots = 2u,
        markdown = false,
        jumbo = false,
        spacedMentions = emptyList(),
        mentionsMe = false,
        replyExcerpt = "hi there",
        reply = null,
        reactions = listOf(FfiReactionChip("👍", 3u, true, listOf("Ben", "Cy"))),
        image = FfiImageRef("media:${"a".repeat(64)}.png", 640u, 480u, "p.png", false, false),
        attachment = null,
        dmImage = dmImage,
        directFileName = null,
        directFileCanAccept = false,
        call = call,
        card = FfiMessageCard.POLL,
        poll = null,
        eventHost = null,
        voiceInvite = false,
        voiceInviteCard = null,
        pinned = true,
        delivery = delivery,
        editPending = false,
        expiresAtMillis = null,
        mine = mine,
        canEdit = mine,
        canDelete = mine,
        canPin = false,
        canBookmark = true,
        bookmarked = false,
        gif = null,
    )

    @Test
    fun aRowKeepsItsColourTreeAndWhatItsMenuMayOffer() {
        val mapped = messageRow(row(delivery = FfiDelivery.PENDING))
        assertEquals(0xFF112233L, mapped.nameColor)
        assertEquals(listOf(Node.Text("hi "), Node.Bold(listOf(Node.Text("there")))), mapped.nodes)
        assertEquals(3, mapped.reactions.single().count)
        assertEquals(listOf("Ben", "Cy"), mapped.reactions.single().others)
        assertEquals(640, mapped.image?.width)
        assertEquals(MessageCard.Poll, mapped.card)
        assertEquals(Delivery.Pending, mapped.delivery)
        assertTrue(mapped.pinned && mapped.canBookmark)
        assertNull(mapped.call)
    }

    @Test
    fun aDmPictureCarriesTheCoresStatusAndACallRowItsRecord() {
        val picture = FfiDmImage(null, FfiDmImageStatus.WAITING, false, true, "p.png", 10u, 20u, false, false, null, null)
        val waiting = messageRow(row(dmImage = picture)).dmImage!!
        assertEquals(DmImageStatus.Waiting, waiting.status)
        assertNull(waiting.error)
        assertTrue(waiting.accepted && !waiting.mine)
        assertEquals(20, waiting.height)
        val refused = messageRow(row(dmImage = picture.copy(status = FfiDmImageStatus.UPLOAD_FAILED, mine = true, uploading = false, failed = "Too big"))).dmImage!!
        assertEquals(DmImageStatus.UploadFailed, refused.status)
        assertEquals("Too big", refused.error)
        assertTrue(refused.mine && refused.upload)
        val file = dmImage(picture.copy(status = FfiDmImageStatus.UPLOAD_FAILED, uploading = false, fileBytes = 42uL))
        assertTrue(file.upload)
        assertFalse(dmImage(picture.copy(status = FfiDmImageStatus.FAILED, uploading = false)).upload)
        val missed = messageRow(row(call = FfiCallRecord(FfiCallOutcome.MISSED, false))).call
        assertEquals(CallRecord(CallOutcome.Missed, outgoing = false), missed)
        assertFalse(messageRow(row()).voiceInvite)
        assertNull(messageRow(row()).voiceInviteCard)
    }

    @Test
    fun aDmWindowNamesThePeerItsCallButtonRings() {
        val window = FfiChatWindow(
            channelId = "c1", name = "Ben", topic = null, isDm = true, dmPeer = "cd".repeat(32), loading = false,
            syncing = true, avatars = emptyMap(), rows = listOf(row()), hasOlder = false, loadingOlder = true, firstUnreadId = "m1", unread = true,
            typing = listOf("Ben"), canSend = true, quickReactions = listOf("👍"), customEmoji = emptyList(),
            gifs = true, stickers = false, polls = true,
        )
        val mapped = chatWindow(window)
        assertEquals("cd".repeat(32), mapped.dmPeer)
        assertTrue(mapped.isDm && mapped.loadingOlder && mapped.unread && mapped.syncing)
        assertEquals("m1", mapped.firstUnreadId)
        assertTrue(mapped.rows.single().dmImage == null)
    }

    @Test
    fun aDmRowHasALastLineOnlyOnceAMessageIsHeld() {
        val last = FfiDmLast(5_000L, true, "see **you**", "see you", false, FfiCallRecord(FfiCallOutcome.DECLINED, true))
        val held = FfiDmRow(
            channelId = "c1", peerPubkey = "cd".repeat(32), name = "Ben", unread = 2u, muted = true,
            preview = "see you", lastAtMillis = 5_000L, standing = FfiDmStanding.INBOX, isContact = true, avatar = null,
            last = last,
        )
        val mapped = dmRow(held)
        assertEquals(2, mapped.unread)
        assertTrue(mapped.muted)
        assertEquals(5_000L, mapped.last?.atMillis)
        assertTrue(mapped.last!!.mine)
        assertEquals("see you", mapped.last!!.plain)
        assertEquals("see **you**", mapped.last!!.content)
        assertEquals(CallRecord(CallOutcome.Declined, outgoing = true), mapped.last!!.call)
        assertNull(dmRow(held.copy(last = null)).last)
    }

    private val voice = FfiVoice(
        channelId = null, joiningChannelId = "v1", channelName = "Lounge", guildName = null,
        phase = FfiVoicePhase.CONNECTING, muted = true, deafened = false, speaking = false, occupants = 3u,
        pingMs = null, health = null, bitrateKbps = 64u, error = null, cameraOn = false, cameraStarting = false,
        sharing = false, soundboardOpen = true, dmCall = false,
    )

    @Test
    fun myVoiceIsTheCallBarWithWhatThisDeviceCouldStart() {
        val video = FfiVideo(
            tiles = emptyList(), cameraOn = false, cameraStarting = false, cameraAvailable = true, cameraDevice = null,
            cameraHeight = 720u, cameraFps = 30u, sharing = false, shareAvailable = false, shareQuality = "medium",
            shareAudio = false, shareWidth = 1280u, shareHeight = 720u, shareFps = 30u, error = "Not available in this build yet.",
        )
        val mapped = myVoice(voice, video)
        assertEquals(VoicePhase.Connecting, mapped.phase)
        assertEquals("v1", mapped.channelId)
        assertEquals("", mapped.guildName)
        assertEquals(3, mapped.connected)
        assertTrue(mapped.cameraAvailable && !mapped.screenAvailable && mapped.soundboardOpen)
        assertEquals("Not available in this build yet.", mapped.error)
        assertFalse(myVoice(voice, null).cameraAvailable)
    }

    @Test
    fun anOccupantSharesWhatTheCoreCallsStreamingAndHasASignalOnlyInMyCall() {
        val occupant = FfiVoiceOccupant(
            pubkey = "ab", name = "Ana", isSelf = false, speaking = true, muted = false, deafened = false, camera = false,
            streaming = true, mobile = false, health = null, volume = 80u, locallyMuted = false, channelId = "v1",
            watchingScreen = true, watchingCamera = false, recentSound = "airhorn", avatar = null, stats = null,
            canDisconnect = false,
        )
        val mapped = voiceOccupant(occupant)
        assertTrue(mapped.sharing && mapped.watchingScreen)
        assertEquals(80, mapped.volume)
        assertNull(mapped.signal)
        assertEquals(VoiceSignal.Poor, voiceOccupant(occupant.copy(health = FfiHealth.POOR)).signal)
        assertFalse(mapped.canDisconnect)
        assertNull(mapped.stats)
        val inMyCall = voiceOccupant(occupant.copy(canDisconnect = true, stats = FfiTrackStats.Unavailable("Ana")))
        assertTrue(inMyCall.canDisconnect)
        assertTrue(inMyCall.stats != null)
    }

    @Test
    fun aGuildCarriesItsLevelingAndPowers() {
        val record = FfiGuild(
            id = "g1", name = "Makers", icon = "M", iconImage = null, banner = "media:wide.jpg", ownerPubkey = "ab", accent = 0xFF00FF00L,
            unread = true, mentions = 2u, muted = false, liveEvent = null,
            leveling = FfiLeveling(true, listOf(FfiLevelTier(100uL, "Regular", null, "⭐", null)), FfiMemberSort.RANK),
            can = FfiGuildAbilities(true, true, false, false, true, false, false, true, false),
        )
        val mapped = guild(record)
        assertEquals(2, mapped.mentions)
        assertEquals("media:wide.jpg", mapped.banner)
        assertEquals(MemberSort.Rank, mapped.leveling.memberSort)
        assertEquals(100L, mapped.leveling.tiers.single().xp)
        assertTrue(mapped.can.manageChannels && mapped.can.owner && mapped.can.canDelete)
        assertFalse(mapped.can.manageGuild)
    }

    @Test
    fun aChannelsKindAndDividerGoBothWays() {
        val record = FfiChannel(
            id = "c1", guildId = "g1", name = "news", kind = FfiChannelKind.DIVIDER, topic = null, position = 4u,
            readOnly = true, markdown = false, divider = FfiDividerStyle.CENTERED, access = null, unread = false,
            mentions = 0u, muted = true, ownMute = false,
        )
        val mapped = channel(record)
        assertEquals(ChannelKind.Divider, mapped.kind)
        assertEquals(DividerStyle.Centered, mapped.divider)
        assertTrue(mapped.muted && !mapped.ownMute)
        for (kind in ChannelKind.entries) assertEquals(kind, channelKind(ffiChannelKind(kind)))
        assertEquals(FfiDividerStyle.TITLE, ffiDivider(DividerStyle.Title))
    }

    @Test
    fun theRailSaysEachProbeAndACallItsPhase() {
        val state = rail(FfiRailState(1u, "k2", mapOf("k1" to FfiServerReach.DOWN, "k2" to FfiServerReach.LOCAL), mapOf("k1" to "refused")))
        assertEquals(ServerReach.Down, state.reach["k1"])
        assertEquals(ServerReach.Local, state.reach["k2"])
        assertEquals("refused", state.downReason["k1"])
        val call = dmCall(FfiDmCall("call", "cd", "Ben", FfiCallPhase.RINGING, null, null, 40u, true, "media:x"))
        assertEquals(CallPhase.Ringing, call.phase)
        assertEquals(40, call.peerVolume)
        assertTrue(call.peerMuted)
        assertEquals("media:x", call.peerAvatar)
    }

    @Test
    fun aVideoTileSaysWhatThisDeviceReceives() {
        val tile = FfiVideoTile(
            pubkey = "ab", name = "Ana", kind = FfiVideoKind.SCREEN, isSelf = false, watching = true, hasTrack = true,
            stalled = false, width = 1280u, height = 720u, fps = 30.0, frames = 12uL, health = null, quality = "medium",
            viewers = listOf("Ben"),
        )
        val mapped = videoTile(tile)
        assertEquals(VideoKind.Screen, mapped.kind)
        assertTrue(mapped.watching && mapped.hasTrack && !mapped.stalled)
        assertEquals(1280, mapped.width)
        assertEquals(30, mapped.fps)
        assertEquals("medium", mapped.quality)
        assertEquals("", mapped.health)
        assertEquals(0, videoTile(tile.copy(width = null)).width)
        assertEquals(listOf("Ben"), mapped.viewers)
        assertFalse(mapped.hasAudio)
    }
}
