package com.discordia.app.media

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PictureSourceTest {
    private val hash = "0123456789abcdef".repeat(4)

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
            "data:image/png;base64,AAAA",
            "file:///sdcard/x.png",
        )) {
            assertNull(raw, PictureSource.of(raw))
        }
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
