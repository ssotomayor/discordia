package com.discordia.app.i18n

import android.content.res.AssetManager
import android.util.Log
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** Parses the catalog once per process, off the main thread; `null` until it has. */
class CatalogLoader(private val assets: AssetManager, scope: CoroutineScope) {
    private val loaded = MutableStateFlow<Catalog?>(null)
    val catalog: StateFlow<Catalog?> = loaded.asStateFlow()

    init {
        scope.launch(Dispatchers.IO) { loaded.value = load() }
    }

    private fun load(): Catalog = try {
        assets.open("messages.json").bufferedReader().use { Catalog.parse(it.readText()) }
    } catch (error: Exception) {
        Log.e("Discordia", "invalid embedded translation catalog", error)
        Catalog.Empty
    }
}

val LocalI18n = staticCompositionLocalOf { I18n.English }

@Composable
@ReadOnlyComposable
fun t(source: String, vararg arguments: String): String = LocalI18n.current.t(source, *arguments)

@Composable
@ReadOnlyComposable
fun t(key: StringKey, vararg arguments: String): String = LocalI18n.current.t(key, *arguments)
