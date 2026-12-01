package com.discordia.app

import android.app.Application
import com.discordia.app.core.Core
import com.discordia.app.core.FakeCore
import com.discordia.app.i18n.CatalogLoader
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/** Owns the core, so an Activity is disposable: recreating one reattaches to the same session. */
class DiscordiaApp : Application() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    lateinit var core: Core
        private set
    lateinit var catalog: CatalogLoader
        private set

    override fun onCreate() {
        super.onCreate()
        catalog = CatalogLoader(assets, scope)
        core = createCore(scope)
    }

    private fun createCore(scope: CoroutineScope): Core {
        check(BuildConfig.DEBUG) { "No Rust core yet (#566 phase 3): only debug builds run, on FakeCore" }
        return FakeCore(scope)
    }
}
