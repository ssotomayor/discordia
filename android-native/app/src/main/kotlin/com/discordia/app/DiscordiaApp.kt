package com.discordia.app

import android.app.Application
import com.discordia.app.core.Core
import com.discordia.app.core.PlatformEvents
import com.discordia.app.core.RealCore
import com.discordia.app.i18n.CatalogLoader
import com.discordia.app.media.Pictures
import com.discordia.app.platform.AndroidPlatform
import com.discordia.app.platform.CoreEvents
import com.discordia.app.platform.CorePlatform
import com.discordia.app.platform.NativeRuntime
import com.discordia.app.platform.NetworkMonitor
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/**
 * Owns the core, so an Activity is disposable: recreating one reattaches to the same session.
 * The core and catalog are lazy because a push may start this process with no UI to serve (trap 40);
 * the core is never shut down here, since the process ends with it.
 */
class DiscordiaApp : Application() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    @Volatile var events: PlatformEvents = CoreEvents

    lateinit var platform: AndroidPlatform
        private set

    @Volatile private var started: Core? = null

    /** The account the Activity's screens were built for, kept across its recreation. */
    var shownAccount: String? = null

    val network: NetworkMonitor by lazy {
        NetworkMonitor(this) {
            events.onNetworkChanged()
            started?.onNetworkChanged()
        }
    }
    val core: Core by lazy { RealCore(scope, CorePlatform(platform), platform).also { started = it } }
    val catalog: CatalogLoader by lazy { CatalogLoader(assets, scope) }
    val pictures: Pictures by lazy { Pictures(this, core) }

    override fun onCreate() {
        super.onCreate()
        NativeRuntime.start(this)
        platform = AndroidPlatform(this, scope) { events }
    }
}
