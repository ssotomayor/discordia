package com.discordia.app.platform

import android.app.Activity
import androidx.activity.result.IntentSenderRequest
import com.discordia.app.core.PlatformError
import com.discordia.app.core.PlatformException
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.AuthorizationResult
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.common.api.Scope
import com.google.android.gms.tasks.Task
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

/** Google matches the app by package and signing certificate, so no client id ships in the APK. */
class DriveAuth(private val bridge: ActivityBridge) {
    suspend fun accessToken(): String {
        val activity = bridge.resumedActivity() ?: throw PlatformException(PlatformError.NoActivity, ActivityBridge.NO_ACTIVITY)
        val request = AuthorizationRequest.builder().setRequestedScopes(listOf(Scope(SCOPE))).build()
        val first = try {
            withContext(Dispatchers.Main) { Identity.getAuthorizationClient(activity).authorize(request) }.await()
        } catch (error: PlatformException) {
            throw error
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            throw failed(error)
        }
        val pending = first.pendingIntent
        val result = if (first.hasResolution() && pending != null) {
            val answer = bridge.startIntentSender(IntentSenderRequest.Builder(pending.intentSender).build())
            val data = answer.data
            if (answer.resultCode != Activity.RESULT_OK || data == null) {
                throw PlatformException(PlatformError.Cancelled, "Google sign-in was cancelled.")
            }
            try {
                Identity.getAuthorizationClient(activity).getAuthorizationResultFromIntent(data)
            } catch (error: Exception) {
                throw failed(error)
            }
        } else {
            first
        }
        return token(result)
    }

    private fun token(result: AuthorizationResult): String {
        val access = result.accessToken
        if (result.grantedScopes.none { it == SCOPE } || access.isNullOrEmpty()) {
            throw PlatformException(
                PlatformError.Denied,
                "Discordia needs access to its own Google Drive folder. Sign in again and leave that box ticked.",
            )
        }
        return access
    }

    private fun failed(error: Exception): PlatformException {
        android.util.Log.w(TAG, "Google authorization failed: ${error.message.orEmpty()}")
        return PlatformException(PlatformError.Failed, "Google sign-in failed. Google Play services may be missing or out of date.")
    }

    private companion object {
        const val SCOPE = "https://www.googleapis.com/auth/drive.appdata"
    }
}

private suspend fun <T> Task<T>.await(): T = suspendCancellableCoroutine { continuation ->
    addOnSuccessListener { value -> continuation.resume(value) }
    addOnFailureListener { error -> continuation.resumeWithException(error) }
}
