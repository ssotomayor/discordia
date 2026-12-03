package com.discordia.app.nav

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf

val LocalBackStack = staticCompositionLocalOf<BackStack> { error("no BackStack provided") }

/** `mobile_back::use_handler`: while [enabled], Back runs [onBack] unless a higher [priority] is up. */
@Composable
fun BackEntry(priority: Int, enabled: Boolean = true, onBack: () -> Unit) {
    val stack = LocalBackStack.current
    val latest by rememberUpdatedState(onBack)
    val id = remember(stack) { stack.newId() }
    DisposableEffect(stack, id, priority, enabled) {
        stack.set(priority, id, if (enabled) ({ latest() }) else null)
        onDispose { stack.set(priority, id, null) }
    }
}
