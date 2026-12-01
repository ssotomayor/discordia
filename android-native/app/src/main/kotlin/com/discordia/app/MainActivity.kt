package com.discordia.app

import android.graphics.Color
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.nav.BackStack
import com.discordia.app.nav.LocalBackStack
import com.discordia.app.ui.AppRoot
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.identity.IdentitySetupViewModel

class MainActivity : ComponentActivity() {
    private val backStack = BackStack()

    // Back never finishes the Activity: with nothing to close it sends the task back (`mobile_back.rs`).
    private val back = object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() {
            backStack.current()?.invoke() ?: moveTaskToBack(true)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
        )
        super.onCreate(savedInstanceState)
        onBackPressedDispatcher.addCallback(this, back)
        backStack.onChange = { syncBack() }
        syncBack()

        val app = application as DiscordiaApp
        setContent {
            val vm: AppViewModel = viewModel(factory = AppViewModel.Factory)
            val setup: IdentitySetupViewModel = viewModel(factory = AppViewModel.Factory)
            val catalog by app.catalog.catalog.collectAsStateWithLifecycle()
            CompositionLocalProvider(LocalBackStack provides backStack) {
                AppRoot(vm, setup, catalog)
            }
        }
    }

    // From Android 12 the system itself sends a root task back, so an idle callback can stand
    // aside and let predictive back show the way home; before that, the default would finish().
    private fun syncBack() {
        back.isEnabled = backStack.current() != null || Build.VERSION.SDK_INT < Build.VERSION_CODES.S
    }
}
