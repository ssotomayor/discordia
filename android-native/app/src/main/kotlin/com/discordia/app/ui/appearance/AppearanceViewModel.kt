package com.discordia.app.ui.appearance

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.ui.chat.IMAGE_EXTENSIONS
import com.discordia.app.ui.components.discardPicked
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The Appearance sheet's open state, its accent palette, and the custom picture's pick. */
class AppearanceViewModel(val core: Core, private val platform: Platform, private val saved: SavedStateHandle) : ViewModel() {

    var open by mutableStateOf(saved[OPEN] ?: false)
        private set

    var paletteOpen by mutableStateOf(saved[PALETTE] ?: false)
        private set

    /** The core's English, or the picker's. */
    var error by mutableStateOf<String?>(null)
        private set

    fun show(on: Boolean) {
        open = on
        saved[OPEN] = on
        if (!on) showPalette(false)
    }

    fun showPalette(on: Boolean) {
        paletteOpen = on
        saved[PALETTE] = on
    }

    fun chooseImage() {
        viewModelScope.launch {
            val path = try {
                platform.pickDocument(IMAGE_EXTENSIONS)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                error = failure.message
                null
            } ?: return@launch
            core.setBackgroundImage(path)
                .onSuccess { error = null }
                .onFailure { error = it.message }
            withContext(Dispatchers.IO) { discardPicked(path) }
        }
    }

    private companion object {
        const val OPEN = "appearance.open"
        const val PALETTE = "appearance.palette"
    }
}
