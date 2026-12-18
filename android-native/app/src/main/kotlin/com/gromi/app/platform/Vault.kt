package com.gromi.app.platform

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.system.Os
import android.util.Log
import com.gromi.app.core.ColdVault
import java.io.File
import java.io.FileOutputStream
import java.security.KeyStore
import java.util.UUID
import javax.crypto.KeyGenerator
import javax.crypto.Mac

/** The HMAC of [Vault.LABEL] under the device's key; [mayCreate] false must never make one. */
fun interface VaultKey {
    fun hmac(mayCreate: Boolean): ByteArray
}

/**
 * The Android vault, byte for byte as installs stored it: a changed alias, label, marker or hex case
 * leaves every stored identity unreadable (trap 23).
 */
object Vault {
    const val ALIAS = "com.gromi.identity-vault.hmac.v1"
    const val LABEL = "gromi/identity-vault/passphrase/v1"
    const val MARKER = "android-keystore-hmac-v1"
    const val MARKER_FILE = "vault.backend"
    private const val PRIVATE_FILE_MODE = 0x180 // 0600

    private val lock = Any()

    fun passphrase(configDir: File, key: VaultKey = KeystoreKey): ByteArray = synchronized(lock) {
        val stored = stateExists(configDir)
        val marker = File(configDir, MARKER_FILE)
        checkMarker(marker)
        val mac = key.hmac(mayCreate = !stored)
        try {
            if (!marker.exists()) writePrivate(marker, MARKER)
            hex(mac)
        } finally {
            mac.fill(0)
        }
    }

    /** Trap 40: a push may run with no Activity; it reads the key it is given a directory for, never makes one. */
    fun coldPassphrase(configDir: File, key: VaultKey = KeystoreKey): ByteArray {
        checkMarker(File(configDir, MARKER_FILE))
        val mac = key.hmac(mayCreate = false)
        try {
            return hex(mac)
        } finally {
            mac.fill(0)
        }
    }

    fun labelBytes(): ByteArray = LABEL.toByteArray(Charsets.US_ASCII)

    fun hex(bytes: ByteArray): ByteArray {
        val digits = "0123456789abcdef"
        val out = ByteArray(bytes.size * 2)
        for (index in bytes.indices) {
            val value = bytes[index].toInt() and 0xff
            out[index * 2] = digits[value ushr 4].code.toByte()
            out[index * 2 + 1] = digits[value and 0x0f].code.toByte()
        }
        return out
    }

    fun stateExists(configDir: File): Boolean {
        if (File(configDir, MARKER_FILE).exists() || File(configDir, "identity.json").exists()) return true
        val identities = File(configDir, "identities")
        if (!identities.exists()) return false
        val entries = identities.list() ?: throw VaultException("read identities: unreadable folder")
        return entries.isNotEmpty()
    }

    fun checkMarker(marker: File) {
        if (!marker.exists()) return
        val text = try {
            marker.readText()
        } catch (error: Exception) {
            throw VaultException("read vault backend: ${error.message}")
        }
        if (text.trim() != MARKER) throw VaultException("The identity vault belongs to another storage backend.")
    }

    private fun writePrivate(path: File, content: String) {
        val parent = path.parentFile ?: throw VaultException("identity path has no parent")
        if (!parent.isDirectory && !parent.mkdirs()) throw VaultException("create config dir: ${parent.path}")
        val tmp = File(parent, ".${path.name}.${UUID.randomUUID()}.tmp")
        try {
            FileOutputStream(tmp).use { output ->
                output.write(content.toByteArray(Charsets.UTF_8))
                output.fd.sync()
            }
            try {
                Os.chmod(tmp.path, PRIVATE_FILE_MODE)
            } catch (error: Exception) {
                Log.w(TAG, "Could not restrict the vault marker", error)
            }
            if (!tmp.renameTo(path)) throw VaultException("write identity: rename failed")
        } catch (error: Exception) {
            tmp.delete()
            throw if (error is VaultException) error else VaultException("write identity: ${error.message}")
        }
    }

    private object KeystoreKey : VaultKey {
        override fun hmac(mayCreate: Boolean): ByteArray {
            val store = KeyStore.getInstance("AndroidKeyStore")
            store.load(null)
            if (!store.containsAlias(ALIAS)) {
                if (!mayCreate) {
                    throw VaultException("The Android Keystore key is missing. Existing identities cannot be opened on this device.")
                }
                create()
            }
            val key = store.getKey(ALIAS, null) ?: throw VaultException("The Android Keystore key is missing. Existing identities cannot be opened on this device.")
            if (key.encoded != null) throw VaultException("Android returned an exportable key instead of a Keystore key.")
            val mac = Mac.getInstance("HmacSHA256")
            mac.init(key)
            val result = mac.doFinal(labelBytes())
            if (result.size != 32) {
                result.fill(0)
                throw VaultException("Android Keystore returned an invalid vault key length.")
            }
            return result
        }

        // `create_vault_key`'s parameters exactly; a different spec is a different key nobody can match.
        private fun create() {
            val generator = KeyGenerator.getInstance("HmacSHA256", "AndroidKeyStore")
            generator.init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_SIGN).setKeySize(256).build())
            generator.generateKey()
        }
    }
}

class VaultException(message: String) : Exception(message)

class KeystoreColdVault(private val configDir: File) : ColdVault {
    override fun passphrase(): ByteArray? = try {
        Vault.coldPassphrase(configDir)
    } catch (error: Exception) {
        Log.w(TAG, "Vault unavailable to a cold process: ${error.javaClass.simpleName}")
        null
    }
}
