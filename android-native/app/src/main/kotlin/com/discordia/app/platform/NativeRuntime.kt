package com.discordia.app.platform

import android.content.Context
import android.util.Log

/**
 * The core library's JVM and application context, once per process and before any core
 * (`android_native.rs`): what tao gave the Dioxus build. It makes no core, folder or thread,
 * so a push-started process runs it too.
 */
object NativeRuntime {
    /** False when WebRTC's Java side did not start: calls then fail to join, chat still works. */
    @Volatile var voice = false
        private set

    /** The library is in the process: its raw JNI entries ([VideoSurfaces]) may be called. */
    @Volatile var loaded = false
        private set

    fun start(context: Context) {
        voice = try {
            System.loadLibrary("discordia")
            loaded = true
            initialize(context)
        } catch (error: UnsatisfiedLinkError) {
            Log.e(TAG, "The core library is not in this APK", error)
            false
        }
        if (!voice) Log.w(TAG, "WebRTC did not start; voice calls are unavailable")
    }

    private external fun initialize(context: Context): Boolean
}
