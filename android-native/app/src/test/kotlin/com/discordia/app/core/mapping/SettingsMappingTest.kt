package com.discordia.app.core.mapping

import com.discordia.app.model.CallOutcome
import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.model.MicStatus
import com.discordia.app.model.MicTestMode
import com.discordia.app.model.Seal
import com.discordia.app.model.TrackStats
import com.discordia.app.model.UpdateCheck
import com.discordia.app.model.UpdatePhase
import com.discordia.app.model.VideoKind
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import com.discordia.app.ffi.Appearance as FfiAppearance
import com.discordia.app.ffi.AudioSettings as FfiAudioSettings
import com.discordia.app.ffi.BlobServers as FfiBlobServers
import com.discordia.app.ffi.CallOutcome as FfiCallOutcome
import com.discordia.app.ffi.ConnectionLeg as FfiConnectionLeg
import com.discordia.app.ffi.ConnectionTransport as FfiConnectionTransport
import com.discordia.app.ffi.DirectoryAnswer as FfiDirectoryAnswer
import com.discordia.app.ffi.GeneralSettings as FfiGeneralSettings
import com.discordia.app.ffi.GeoPoint as FfiGeoPoint
import com.discordia.app.ffi.MediaStats as FfiMediaStats
import com.discordia.app.ffi.MicConfig as FfiMicConfig
import com.discordia.app.ffi.MicProfile as FfiMicProfile
import com.discordia.app.ffi.MicRecommendation as FfiMicRecommendation
import com.discordia.app.ffi.MicStatus as FfiMicStatus
import com.discordia.app.ffi.MicTest as FfiMicTest
import com.discordia.app.ffi.MicTestMode as FfiMicTestMode
import com.discordia.app.ffi.PatternChoice as FfiPatternChoice
import com.discordia.app.ffi.PublicHost as FfiPublicHost
import com.discordia.app.ffi.ScreenStats as FfiScreenStats
import com.discordia.app.ffi.Seal as FfiSeal
import com.discordia.app.ffi.SizeBounds as FfiSizeBounds
import com.discordia.app.ffi.SoundboardSound as FfiSoundboardSound
import com.discordia.app.ffi.ThemeChoice as FfiThemeChoice
import com.discordia.app.ffi.TrackStats as FfiTrackStats
import com.discordia.app.ffi.UpdateCheck as FfiUpdateCheck
import com.discordia.app.ffi.UpdatePhase as FfiUpdatePhase
import com.discordia.app.ffi.UpdateState as FfiUpdateState
import com.discordia.app.ffi.Video as FfiVideo
import com.discordia.app.ffi.VideoKind as FfiVideoKind
import com.discordia.app.ffi.VideoTile as FfiVideoTile
import com.discordia.app.ffi.YourConnection as FfiYourConnection

/** The settings, voice and account-card records, built by hand: no library is loaded. */
class SettingsMappingTest {
    private val mic = FfiMicConfig(
        profile = FfiMicProfile.NOISY, echo = true, highPass = false, gate = true, voiceDetection = true, headphones = false,
        threshold = 42u, volume = 150u, agc = false, denoise = true, suppression = 24u,
    )

    private val audio = FfiAudioSettings(
        mic = mic, profiles = emptyList(), sensitivityPercent = 40u, sensitivityLabel = "-30 dB", echoHint = false,
        inputs = listOf("Built-in", "Headset"), selectedInput = "Headset", outputs = listOf("Speaker"), selectedOutput = null,
        active = true, inputInUse = "Headset", outputInUse = "Speaker", fallbackInput = null, disabled = true,
        denoisePaused = true, bypassSupported = false, bypass = false, bypassError = null, voiceBitrateKbps = 48u,
        sfxVolume = 70u, soundboardVolume = 30u,
    )

    private val video = FfiVideo(
        tiles = emptyList(), cameraOn = false, cameraStarting = false, cameraAvailable = true, cameraDevice = "1",
        cameraHeight = 1080u, cameraFps = 60u, sharing = false, shareAvailable = true, shareQuality = "crisp",
        shareAudio = false, shareWidth = 1920u, shareHeight = 1080u, shareFps = 60u, error = null,
    )

    @Test
    fun theSettingsAreThreeOfTheCoresRecordsInOne() {
        val general = FfiGeneralSettings(
            showMobilePresence = false, mobilePresenceNextConnect = true, notifyDms = true, notifyMentions = false,
            notificationText = false, publishGlobalLevel = true, global = null,
        )
        val mapped = appSettings(general, audio, video, adaptive = true)
        assertFalse(mapped.showMobilePresence || mapped.dmNotificationText)
        assertTrue(mapped.mobilePresenceOnReconnect && mapped.publishGlobalLevel && mapped.screenshareAdaptiveQuality)
        assertEquals("Headset", mapped.selectedInputDevice)
        assertEquals(48, mapped.voiceBitrateKbps)
        assertEquals(30, mapped.soundboardVolume)
        assertEquals("1", mapped.cameraDeviceId)
        assertEquals(1080 to 60, mapped.cameraHeight to mapped.cameraFps)
        assertEquals("crisp", mapped.screenshareQuality)
        assertFalse(mapped.screenshareAudio)
        val push = pushPreferences(general)
        assertTrue(push.dms && !push.mentions)
    }

    @Test
    fun theMicrophoneGoesToTheCoreAsItCameAndItsDevicesSayWhatHoldsThem() {
        val mapped = micConfig(mic)
        assertEquals(MicProfile.Noisy, mapped.profile)
        assertEquals(42, mapped.threshold)
        assertEquals(mic, ffiMicConfig(mapped))
        assertEquals(0u, ffiMicConfig(MicConfig(volume = -5)).volume)
        for (profile in MicProfile.entries) assertEquals(profile, micProfile(ffiMicProfile(profile)))
        for (mode in MicTestMode.entries) assertEquals(mode, micTestMode(ffiMicTestMode(mode)))
        val state = audioState(audio)
        assertTrue(state.inUse && state.reconnecting && state.denoisePaused)
        assertEquals("Headset", state.activeInput)
        assertEquals(listOf("Speaker"), state.outputs)
    }

    @Test
    fun theTestCarriesItsLevelsAndTheRecommendation() {
        val test = FfiMicTest(
            mode = FfiMicTestMode.READY, status = FfiMicStatus.INPUT_HIGH, statusTitle = "", statusDetail = "",
            statusAction = null, monitorPeak = 10u, recordingPeak = 900u, callPeak = 0u, meterPercent = 90u,
            elapsedMs = 15_000uL, totalMs = 15_000uL, instruction = null, reading = false,
            recommendation = FfiMicRecommendation(FfiMicProfile.BALANCED, 120u, 30u, "-40 dB", false, true, false),
            error = "Microphone unavailable", inCall = true,
        )
        val mapped = micTest(test)
        assertEquals(MicTestMode.Ready, mapped.mode)
        assertEquals(MicStatus.InputHigh, mapped.status)
        assertEquals(900, mapped.recordingPeak)
        assertEquals(15_000L, mapped.elapsedMs)
        assertEquals(MicProfile.Balanced, mapped.recommendation?.profile)
        assertTrue(mapped.recommendation!!.limitedGain && mapped.inCall)
        assertEquals("Microphone unavailable", mapped.error)
    }

    @Test
    fun anUpdateReadsAsAndroidReachesItAndItsTagGivesTheVersionCode() {
        val state = FfiUpdateState(
            installedVersion = "v0.1.0-pre.800", availableVersion = "v0.1.0-pre.862", releaseUrl = null,
            downloadable = true, check = FfiUpdateCheck.CURRENT, checkError = null, phase = FfiUpdatePhase.OPENED,
            phaseError = null, readyPath = "/x.apk", installError = "no", downloaded = 5uL, total = 10uL, percent = 50u,
            lastCheckedMillis = 99L, dismissed = true, inCall = false, canCheck = true, title = "", detail = "", kind = "",
        )
        val mapped = updateState(state)
        assertEquals(UpdatePhase.Finished, mapped.phase)
        assertEquals(UpdateCheck.Current, mapped.check)
        assertEquals(99L, mapped.lastChecked)
        assertEquals(10L, mapped.total)
        assertTrue(mapped.offered && mapped.dismissed)
        assertEquals(UpdatePhase.Downloading, updateState(state.copy(phase = FfiUpdatePhase.DOWNLOADING)).phase)
        assertEquals(862L, releaseNumber("v0.1.0-pre.862"))
        assertNull(releaseNumber("v0.2.0"))
        assertNull(releaseNumber("0.1.0-dev+a1b2c3d"))
        assertNull(releaseNumber("v0.1.0-pre.x"))
        assertNull(releaseNumber("v0.1.0-pre.3000000000"))
    }

    @Test
    fun yourConnectionIsTheCoresLegsInItsOrder() {
        val legs = listOf(
            FfiConnectionLeg("channels · members", "Server", "host:7443", FfiSeal.END_TO_END, "QUIC", true, true, "via relay"),
            FfiConnectionLeg("your key", "Stays here", "never sent", FfiSeal.LOCAL, "never", false, false, null),
        )
        val mapped = topology(FfiYourConnection("this client", "On the server's disk", legs, FfiConnectionTransport.QUIC, voiceSealed = true, listedPublic = false))
        assertEquals("this client", mapped.you)
        assertEquals(listOf(Seal.EndToEnd, Seal.Local), mapped.legs.map { it.seal })
        assertEquals("host:7443", mapped.legs[0].where)
        assertEquals("via relay", mapped.legs[0].via)
        assertTrue(mapped.legs[0].holdsDb && !mapped.legs[1].travels)
        assertEquals(Seal.InTransit, seal(FfiSeal.IN_TRANSIT))
    }

    @Test
    fun statsKeepEachVoicesKindAndTheShareItsNumbers() {
        val stats = FfiMediaStats(
            voice = listOf(
                FfiTrackStats.Unavailable("Ben"),
                FfiTrackStats.Inbound("Ana", 1.5, null, 3uL, 0.2, 12.0, 60.0, 4uL),
                FfiTrackStats.Outbound("Me", 48u, 50u, 64u, null),
            ),
            screenOut = FfiScreenStats(
                true, 1920u, 1080u, 30.0, 1280u, 720u, 29.5, "VP8", null, null, "bandwidth", 100uL, 2000uL, -1L, 2500u,
                3000u, null, null, null, null, null, null, null, null, null, null,
            ),
            screenIn = null,
            nativeScreenShare = true,
        )
        val mapped = mediaStats(stats)
        assertEquals("Ben", (mapped.voice[0] as TrackStats.Unavailable).name)
        assertEquals(3L, (mapped.voice[1] as TrackStats.Inbound).discardedPackets)
        assertEquals(64, (mapped.voice[2] as TrackStats.Outbound).targetKbps)
        assertEquals(1280, mapped.screenOut?.encodedWidth)
        assertEquals(-1L, mapped.screenOut?.packetsLost)
        assertNull(mapped.screenIn)
        assertTrue(mapped.nativeScreenShare)
    }

    @Test
    fun appearanceDrawsTheBackgroundFromTheFileTheAdapterKeeps() {
        val record = FfiAppearance(
            theme = "midnight", themes = listOf(FfiThemeChoice("midnight", "Midnight", "#000000")), accent = "#ff8800",
            keepMyAccent = true, pattern = "dots", patterns = listOf(FfiPatternChoice("dots", "Dots")), hasBackground = true,
            backgroundDim = 40u, textSize = 110u, emojiSize = 90u, reactionSize = 100u,
            textBounds = FfiSizeBounds(80u, 140u), emojiBounds = FfiSizeBounds(50u, 200u),
        )
        val mapped = appearance(record, "/cache/background/1")
        assertEquals("/cache/background/1", mapped.background)
        assertEquals("#ff8800", mapped.accent)
        assertEquals(110, mapped.textSizePercent)
        assertTrue(mapped.keepMyAccent)
        assertNull(appearance(record.copy(hasBackground = false), null).background)
    }

    @Test
    fun aCropTravelsAsAFileAndGoesBackAsTheDataUrlItCameAs() {
        val bytes = byteArrayOf(-119, 80, 78, 71, 0, 1, 2)
        val value = dataUrlOf("image/png", bytes)
        val (mime, back) = dataUrl(value)!!
        assertEquals("image/png", mime)
        assertArrayEquals(bytes, back)
        assertNull(dataUrl("media:${"a".repeat(64)}.png"))
        assertNull(dataUrl("data:image/png,raw"))
        assertNull(dataUrl("data:image/png;base64,!!!"))
        assertEquals("gif", cropExtension("image/gif"))
        assertEquals("png", cropExtension("image/avif"))
        assertEquals("image/jpeg", cropMime("/cache/crops/1/crop.jpg"))
        assertNull(cropMime("/cache/crops/1/crop"))
        assertEquals("image/gif", pictureMime("GIF89a".toByteArray()))
        assertEquals("image/jpeg", pictureMime(byteArrayOf(-1, -40, -1, 0)))
        assertEquals("image/webp", pictureMime("RIFF\u0000\u0000\u0000\u0000WEBPVP8".toByteArray()))
        assertEquals("image/png", pictureMime(bytes))
    }

    @Test
    fun homeAndTheAccountCardReadTheCoresAnswers() {
        val answer = FfiDirectoryAnswer(
            "rv.example:7000", "rv.example",
            listOf(FfiPublicHost("fox", "Fox", null, 30uL, true, true, FfiGeoPoint(40.4, -3.7))),
            null,
        )
        val mapped = directoryAnswer(answer)
        assertEquals("rv.example:7000", mapped.rendezvous)
        val host = mapped.hosts!!.single()
        assertEquals(30L, host.idleSecs)
        assertEquals(-3.7, host.location!!.lon, 0.0)
        assertNull(directoryAnswer(answer.copy(hosts = null, error = "refused")).hosts)
        val servers = blobServers(FfiBlobServers("https://a", null, listOf("https://a", "https://b"), listOf("https://b")))
        assertEquals(listOf("https://b"), servers.added)
        assertNull(servers.dmFiles)
        assertEquals(CallOutcome.Busy, callOutcome(FfiCallOutcome.BUSY))
    }

    @Test
    fun theSoundboardAndTheStripAreTheCallsAsTheCoreListsThem() {
        val sound = soundboardSound(FfiSoundboardSound("s1", "Airhorn", "🎺", emojiMedia = null, ready = false, favorite = true))
        assertTrue(sound.favorite && !sound.ready)
        assertEquals("🎺", sound.emoji)
        val tile = FfiVideoTile("ab", "Ana", FfiVideoKind.CAMERA, true, false, true, false, 640u, 360u, null, 1uL, "waiting-video", null, emptyList())
        val state = videoState(video.copy(tiles = listOf(tile)))
        assertEquals(VideoKind.Camera, state.tiles.single().kind)
        assertTrue(state.tiles.single().isSelf)
        assertEquals("waiting-video", state.tiles.single().health)
        assertEquals(0, state.tiles.single().fps)
        assertNull(state.share)
    }
}
