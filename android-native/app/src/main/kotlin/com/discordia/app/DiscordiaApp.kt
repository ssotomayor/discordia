package com.discordia.app

import android.app.Application
import com.discordia.app.core.Core
import com.discordia.app.core.FakeCore
import com.discordia.app.core.NoopPlatformEvents
import com.discordia.app.core.PlatformEvents
import com.discordia.app.i18n.CatalogLoader
import com.discordia.app.media.Pictures
import com.discordia.app.platform.AndroidPlatform
import com.discordia.app.platform.NetworkMonitor
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/**
 * Owns the core, so an Activity is disposable: recreating one reattaches to the same session.
 * The core and catalog are lazy because a push may start this process with no UI to serve (trap 40).
 */
class DiscordiaApp : Application() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    @Volatile var events: PlatformEvents = NoopPlatformEvents

    lateinit var platform: AndroidPlatform
        private set

    val network: NetworkMonitor by lazy { NetworkMonitor(this) { events.onNetworkChanged() } }
    val core: Core by lazy { createCore(scope) }
    val catalog: CatalogLoader by lazy { CatalogLoader(assets, scope) }
    val pictures: Pictures by lazy { Pictures(this, core) }

    override fun onCreate() {
        super.onCreate()
        platform = AndroidPlatform(this, scope) { events }
    }

    private fun createCore(scope: CoroutineScope): Core {
        check(BuildConfig.DEBUG) { "No Rust core yet (#566 phase 3): only debug builds run, on FakeCore" }
        return FakeCore(scope)
    }
}
