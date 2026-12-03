package com.discordia.app.ui.workspace

import org.junit.Assert.assertEquals
import org.junit.Test

class DmKeyTest {
    private val hex = "5b6946cdc5a45d9b6c04101c0a5261a275e75379ae5ee91c49f9b6c6ae3a791a"

    private fun error(input: String): String? = pubkeyFromInput(input).exceptionOrNull()?.message

    @Test
    fun anNpubDecodesToItsHexKey() {
        assertEquals(hex, pubkeyFromInput("  npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7val ").getOrNull())
    }

    @Test
    fun aBech32mChecksumIsAcceptedAsTheCrateAcceptsIt() {
        assertEquals(hex, pubkeyFromInput("npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqkhwqca").getOrNull())
    }

    @Test
    fun aKeyIsSpelledAsItsNpubAndBack() {
        val npub = "npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7val"
        assertEquals(npub, npubOf(hex))
        assertEquals(hex, pubkeyFromInput(npubOf(hex)).getOrNull())
        assertEquals("not a key", npubOf("not a key"))
    }

    @Test
    fun hexInEitherCaseComesBackLowercase() {
        assertEquals(hex, pubkeyFromInput(hex.uppercase()).getOrNull())
    }

    @Test
    fun eachMistakeSaysWhatTheRustSays() {
        assertEquals("that is a private key — you want the npub, not the nsec", error("nsec1abc"))
        assertEquals(
            "not a valid npub: no valid bech32 or bech32m checksum",
            error("npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7vam"),
        )
        assertEquals("not a valid npub: parsing failed", error("npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7vab"))
        assertEquals("not a valid npub: parsing failed", error("npub1TD55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7val"))
        assertEquals(
            "expected an npub, got 'npubx'",
            error("npubx1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqc6sdcx"),
        )
        assertEquals("an npub decodes to 32 bytes", error("npub1td55dnw953wekmqyzqwq55np5f67w5me2z6sv2"))
        assertEquals("not an npub or a hex key", error("zz"))
        assertEquals("not an npub or a hex key", error("abc"))
        assertEquals("a nostr pubkey is 32 bytes (64 hex characters)", error("abcd"))
    }
}
