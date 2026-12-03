package com.discordia.app.platform

import java.io.File
import java.security.MessageDigest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class VaultTest {
    @get:Rule
    val folder = TemporaryFolder()

    private class FakeKey(private val mac: ByteArray) : VaultKey {
        val asked = mutableListOf<Boolean>()
        var handedOut: ByteArray? = null

        override fun hmac(mayCreate: Boolean): ByteArray {
            asked.add(mayCreate)
            return mac.copyOf().also { handedOut = it }
        }
    }

    @Test
    fun thePersistentValuesAreAndroidRsOwn() {
        assertEquals("com.discordia.identity-vault.hmac.v1", Vault.ALIAS)
        assertEquals("discordia/identity-vault/passphrase/v1", Vault.LABEL)
        assertEquals("android-keystore-hmac-v1", Vault.MARKER)
        assertEquals("vault.backend", Vault.MARKER_FILE)
        assertEquals(38, Vault.labelBytes().size)
        assertArrayEquals(byteArrayOf(100, 105, 115, 99, 111), Vault.labelBytes().copyOf(5))
    }

    @Test
    fun thePassphraseIsLowercaseHexLikeHexEncode() {
        assertEquals("000f10ff7f80", String(Vault.hex(byteArrayOf(0, 15, 16, -1, 127, -128)), Charsets.US_ASCII))
        // HMAC-SHA256(key = 32 × 0x0b, LABEL), from Python's hmac: what the Keystore key computes, formatted.
        val mac = hmacSha256(ByteArray(32) { 0x0b }, Vault.labelBytes())
        assertEquals(
            "7f5189dd7a89ead90678b62497b093094f8054967cc2d9542ca252bb1171945f",
            String(Vault.hex(mac), Charsets.US_ASCII),
        )
    }

    @Test
    fun aFirstRunMakesTheKeyAndWritesTheMarker() {
        val dir = folder.newFolder("first")
        val key = FakeKey(ByteArray(32) { it.toByte() })
        val passphrase = Vault.passphrase(dir, key)
        assertEquals(listOf(true), key.asked)
        assertEquals(64, passphrase.size)
        assertEquals("android-keystore-hmac-v1", File(dir, "vault.backend").readText())
        assertTrue("The raw HMAC is wiped once formatted", key.handedOut!!.all { it == 0.toByte() })
        Vault.passphrase(dir, key)
        assertEquals("A later run must never make a new key", listOf(true, false), key.asked)
    }

    @Test
    fun storedIdentitiesForbidANewKey() {
        val withIdentities = folder.newFolder("identities-present")
        File(withIdentities, "identities").mkdir()
        File(withIdentities, "identities/x.json").writeText("{}")
        val key = FakeKey(ByteArray(32))
        Vault.passphrase(withIdentities, key)
        assertEquals(listOf(false), key.asked)

        val legacy = folder.newFolder("legacy")
        File(legacy, "identity.json").writeText("{}")
        assertTrue(Vault.stateExists(legacy))

        val empty = folder.newFolder("empty-identities")
        File(empty, "identities").mkdir()
        assertTrue("An empty identities folder holds nothing to lose", !Vault.stateExists(empty))
    }

    @Test
    fun anotherBackendsMarkerIsRefusedBeforeTheKeystoreIsTouched() {
        val dir = folder.newFolder("file-backend")
        File(dir, "vault.backend").writeText("file")
        val key = FakeKey(ByteArray(32))
        try {
            Vault.passphrase(dir, key)
            fail("A file-backed vault must not be opened with the Keystore")
        } catch (error: VaultException) {
            assertEquals("The identity vault belongs to another storage backend.", error.message)
        }
        assertTrue(key.asked.isEmpty())
        File(dir, "vault.backend").writeText(" android-keystore-hmac-v1\n")
        Vault.checkMarker(File(dir, "vault.backend"))
    }

    @Test
    fun theColdPathNeverMakesAKey() {
        val dir = folder.newFolder("cold")
        val key = FakeKey(ByteArray(32) { 1 })
        assertEquals("01".repeat(32), String(Vault.coldPassphrase(dir, key), Charsets.US_ASCII))
        assertEquals(listOf(false), key.asked)
        assertTrue("The cold path writes nothing", !File(dir, "vault.backend").exists())
    }

    private fun hmacSha256(key: ByteArray, message: ByteArray): ByteArray {
        val block = ByteArray(64).also { key.copyInto(it) }
        val inner = MessageDigest.getInstance("SHA-256").run {
            update(ByteArray(64) { (block[it].toInt() xor 0x36).toByte() })
            update(message)
            digest()
        }
        return MessageDigest.getInstance("SHA-256").run {
            update(ByteArray(64) { (block[it].toInt() xor 0x5c).toByte() })
            update(inner)
            digest()
        }
    }
}
