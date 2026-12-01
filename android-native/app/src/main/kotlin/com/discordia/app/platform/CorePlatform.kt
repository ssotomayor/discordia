package com.discordia.app.platform

import com.discordia.app.core.PlatformException
import com.discordia.app.ffi.CoreException
import com.discordia.app.ffi.Platform as FfiPlatform

/**
 * What the Rust core asks of Android, answered by [AndroidPlatform]. The folders are the Dioxus
 * build's, where existing installs keep their keys, and the vault is `android.rs`'s byte for byte.
 */
class CorePlatform(private val platform: AndroidPlatform) : FfiPlatform {
    override fun configDir(): String = platform.configDir()
    override fun cacheDir(): String = platform.cacheDir()
    override fun systemLanguage(): String = platform.systemLanguage()

    // `Vault.passphrase` reads and writes `vault.backend`; the core only checks the answer's shape.
    override fun vaultPassphrase(): ByteArray = try {
        platform.vaultPassphrase()
    } catch (error: PlatformException) {
        throw CoreException.Failed(error.message ?: "The identity vault could not be opened.")
    }
}
