package com.discordia.app.platform

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.util.Log

/** The default network's callbacks, reduced to "look again"; iroh does not hear them itself on Android. */
class NetworkSignal(private val changed: () -> Unit) {
    fun available() = changed()
    fun lost() = changed()
    fun linkChanged() = changed()

    // Access can come back after onResume with no network change; a blocked network is not worth a retry.
    fun blockedChanged(blocked: Boolean) {
        if (!blocked) changed()
    }
}

/** Application-scoped: a call in the background outlives the Activity and still needs the news. */
class NetworkMonitor(private val context: Context, changed: () -> Unit) {
    private val signal = NetworkSignal(changed)
    private var callback: ConnectivityManager.NetworkCallback? = null

    @Synchronized
    fun start() {
        if (callback != null) return
        val manager = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        val watcher = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = signal.available()
            override fun onLost(network: Network) = signal.lost()
            override fun onBlockedStatusChanged(network: Network, blocked: Boolean) {
                Log.i(TAG, "App network access blocked=$blocked")
                signal.blockedChanged(blocked)
            }
            override fun onLinkPropertiesChanged(network: Network, linkProperties: LinkProperties) = signal.linkChanged()
        }
        try {
            manager.registerDefaultNetworkCallback(watcher)
            callback = watcher
        } catch (error: Exception) {
            Log.w(TAG, "Could not monitor network changes", error)
        }
    }
}
