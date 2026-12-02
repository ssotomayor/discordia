package com.discordia.app

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.media.LocalPictures
import com.discordia.app.nav.BackStack
import com.discordia.app.nav.LocalBackStack
import com.discordia.app.platform.ActivityHost
import com.discordia.app.ui.AppRoot
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.identity.IdentitySetupViewModel

class MainActivity : ComponentActivity(), ActivityHost {
    private val backStack = BackStack()
    private val app: DiscordiaApp get() = application as DiscordiaApp

    // Registered at construction, as the Activity Result API requires; results land in the
    // application-scoped bridge, so one that arrives after a recreation still finds its waiter.
    private val permissionLauncher = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        app.platform.bridge.onPermissionResult(it)
    }
    private val resultLauncher = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        app.platform.bridge.onActivityResult(it)
    }
    private val senderLauncher = registerForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) {
        app.platform.bridge.onIntentSenderResult(it)
    }

    override val activity: Activity get() = this
    override fun launchPermission(permission: String) = permissionLauncher.launch(permission)
    override fun launchForResult(intent: Intent) = resultLauncher.launch(intent)
    override fun launchIntentSender(request: IntentSenderRequest) = senderLauncher.launch(request)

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
        app.platform.bridge.attach(this)
        app.network.start()
        app.platform.openFromNotification(intent)
        onBackPressedDispatcher.addCallback(this, back)
        backStack.onChange = { syncBack() }
        syncBack()

        setContent {
            val vm: AppViewModel = viewModel(factory = AppViewModel.Factory)
            val setup: IdentitySetupViewModel = viewModel(factory = AppViewModel.Factory)
            val catalog by app.catalog.catalog.collectAsStateWithLifecycle()
            CompositionLocalProvider(LocalBackStack provides backStack, LocalPictures provides app.pictures.loader) {
                AppRoot(vm, setup, catalog)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        app.platform.openFromNotification(intent)
    }

    override fun onResume() {
        super.onResume()
        app.platform.onResume(this)
    }

    override fun onPause() {
        app.platform.onPause(this)
        super.onPause()
    }

    override fun onDestroy() {
        app.platform.bridge.detach(this, finishing = isFinishing && !isChangingConfigurations)
        super.onDestroy()
    }

    // From Android 12 the system itself sends a root task back, so an idle callback can stand
    // aside and let predictive back show the way home; before that, the default would finish().
    private fun syncBack() {
        back.isEnabled = backStack.current() != null || Build.VERSION.SDK_INT < Build.VERSION_CODES.S
    }
}
