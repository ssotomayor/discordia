package com.discordia.app.model

import org.junit.Assert.assertEquals
import org.junit.Test

class FingerprintTest {
    // Expected values computed from identity.rs's arithmetic (u32 wrapping), so both clients agree.
    @Test
    fun colorSignatureMatchesTheRustDerivation() {
        assertEquals(listOf(Hsl(131, 75, 64), Hsl(14, 65, 60), Hsl(357, 65, 59)), Fingerprint.colorSignature("ana", 3))
        assertEquals(listOf(Hsl(119, 71, 61), Hsl(138, 80, 67)), Fingerprint.colorSignature("0f".repeat(32), 2))
    }

    @Test
    fun discriminatorIsTheLastFourCharacters() {
        assertEquals("791a", Fingerprint.discriminator("5b6946cdc5a45d9b6c04101c0a5261a275e75379ae5ee91c49f9b6c6ae3a791a"))
        assertEquals("abc", Fingerprint.discriminator("abc"))
    }

    @Test
    fun initialsTakeTheFirstTwoWords() {
        assertEquals("FG", Fingerprint.initials("Friday Game Night"))
        assertEquals("M", Fingerprint.initials("makers"))
        assertEquals("", Fingerprint.initials("   "))
    }

    @Test
    fun shortNpubKeepsBothEnds() {
        assertEquals("npub1td55dnw…7val", Fingerprint.shortNpub("npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7val", 12, 4))
    }

    @Test
    fun usernamesDropUnsafeCharactersBeforeTheCap() {
        assertEquals("ana", truncateUsername("a\u0000n‮a "))
        assertEquals(MAX_USERNAME_LEN, truncateUsername("\u0007".repeat(40) + "x".repeat(40)).length)
        assertEquals("😀".repeat(MAX_USERNAME_LEN), truncateUsername("😀".repeat(40)))
    }
}
