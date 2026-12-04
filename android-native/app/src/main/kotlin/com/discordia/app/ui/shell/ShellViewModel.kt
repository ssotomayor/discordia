package com.discordia.app.ui.shell

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel

/** Which tab is up, kept across process death; any screen may turn to another. */
class ShellViewModel(private val saved: SavedStateHandle) : ViewModel() {

    var tab by mutableStateOf(ShellTab.entries.firstOrNull { it.name == saved.get<String>(TAB) } ?: ShellTab.Servers)
        private set

    /** A channel was chosen from outside the workspace: it should open on that chat, once. */
    var chatAsked by mutableStateOf(false)

    fun show(next: ShellTab) {
        tab = next
        saved[TAB] = next.name
    }

    private companion object {
        const val TAB = "shellTab"
    }
}
