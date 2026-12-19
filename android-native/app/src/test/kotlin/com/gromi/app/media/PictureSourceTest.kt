package com.gromi.app.media

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PictureSourceTest {
    private val hash = "0123456789abcdef".repeat(4)

    @Test
    fun offlineAvatarLookupIsLimitedToItsOwnerAndNeverParsedAsChatMedia() {
        val cached = "cached-avatar:$hash"
        assertEquals(PictureSource.Media(cached), PictureSource.avatar(cached, hash))
        assertNull(PictureSource.avatar(cached, "ab".repeat(32)))
        assertNull(PictureSource.of(cached))
        assertEquals(PictureSource.Media("media:$hash.png"), PictureSource.avatar("media:$hash.png", hash))
    }

    // `media::sanitize`: exactly the names the store writes.
    @Test
    fun aSentinelIsSixtyFourLowercaseHexAndAStoredExtension() {
        for (extension in MediaSentinel.EXTENSIONS) {
            assertEquals("media:$hash.$extension", MediaSentinel.parse("media:$hash.$extension"))
        }
        for (raw in listOf(
            "media:${hash.uppercase()}.png",
            "media:$hash.PNG",
            "media:$hash.jpeg",
            "media:$hash.png.png",
            "media:${hash.dropLast(1)}.png",
            "media:${hash}0.png",
            "media:${hash.dropLast(1)}g.png",
            "media:$hash",
            "media:.png",
            "MEDIA:$hash.png",
            "$hash.png",
            "media:../$hash.png",
            "preview-v2:$hash.png",
        )) {
            assertNull(raw, MediaSentinel.parse(raw))
        }
    }

    @Test
    fun onlyTheCoresTwoGiphyRenditionsLoadOverTheNetwork() {
        assertEquals(
            PictureSource.Giphy("https://media.giphy.com/media/3o7TKSjRrfIPjeiVyM/100.webp"),
            PictureSource.of("https://media.giphy.com/media/3o7TKSjRrfIPjeiVyM/100.webp"),
        )
        assertEquals(
            PictureSource.Giphy("https://media.giphy.com/media/abc123/200.webp"),
            PictureSource.of("https://media.giphy.com/media/abc123/200.webp"),
        )
        for (raw in listOf(
            "http://media.giphy.com/media/abc/200.webp",
            "https://media.giphy.com/media/abc/giphy.gif",
            "https://media.giphy.com.evil.example/media/abc/200.webp",
            "https://evil.example/media.giphy.com/media/abc/200.webp",
            "https://media.giphy.com/media/a%2Fb/200.webp",
            "https://media.giphy.com/media/../x/200.webp",
            "https://media.giphy.com/media/abc/200.webp?x=1",
            "https://example.com/cat.png",
            "file:///sdcard/x.png",
        )) {
            assertNull(raw, PictureSource.of(raw))
        }
    }

    // `profile_picture`, `event_cover` and my own avatar hand back `data:` URLs, which `Core.media` resolves.
    @Test
    fun anEmbeddedPictureIsABase64DataUrlOfAPictureType() {
        for (raw in listOf(
            "data:image/png;base64,iVBORw0KGgo=",
            "data:image/jpeg;base64,/9j/4AAQ",
            "data:image/gif;base64,R0lGODlhAQABAAAAACw=",
            "data:image/webp;base64,UklGRg==",
        )) {
            val source = PictureSource.of(raw)
            assertTrue(raw, source is PictureSource.Embedded)
            assertEquals(raw, (source as PictureSource.Embedded).url)
        }
        assertEquals("image/jpeg", DataPicture.mimeType("data:image/jpeg;base64,/9j/4AAQ"))
        for (raw in listOf(
            "data:image/png,iVBORw0KGgo=",
            "data:image/png;base64,",
            "data:image/png;base64,iVBORw0KGgo",
            "data:image/png;base64,iVBO Rw0K",
            "data:image/png;base64,iV=ORw0K",
            "data:image/svg+xml;base64,PHN2Zz4=",
            "data:text/html;base64,PGI+aGk8L2I+",
            "data:;base64,AAAA",
            "DATA:image/png;base64,AAAA",
            "blob:image/png;base64,AAAA",
            "https://example.com/data:image/png;base64,AAAA",
        )) {
            assertNull(raw, PictureSource.of(raw))
        }
    }

    @Test
    fun aLargeDataUrlIsCachedUnderItsDigest() {
        val big = "data:image/png;base64," + "A".repeat(4 * 1024 * 1024)
        val key = DataPicture.key(big)
        assertEquals("data:".length + 64, key.length)
        assertTrue(key.removePrefix("data:").all { it in '0'..'9' || it in 'a'..'f' })
        assertEquals(PictureSource.of(big), PictureSource.of(big))
        assertNotEquals(key, DataPicture.key(big.dropLast(4) + "AAAB"))
    }

    @Test
    fun aModelFieldIsASentinelOrNothing() {
        assertEquals(PictureSource.Media("media:$hash.gif"), PictureSource.of("media:$hash.gif"))
        assertNull(PictureSource.of(null))
        assertNull(PictureSource.of("🔥"))
    }

    @Test
    fun theMimeTypeFollowsTheExtension() {
        assertEquals("image/jpeg", MediaSentinel.mimeType("media:$hash.jpg"))
        assertEquals("image/gif", MediaSentinel.mimeType("media:$hash.gif"))
        assertNull(MediaSentinel.mimeType("media:$hash.bin"))
    }
}
