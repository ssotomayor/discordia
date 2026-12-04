package com.discordia.app.ui.shell

import com.discordia.app.model.Selection

/** The app's three places, in bar order. */
enum class ShellTab { Servers, Messages, You }

/**
 * Where a change of selection made elsewhere (a notification, a profile's Message, a saved message,
 * an invite's Join) sends the shell. The first channel of a session turns nothing: nobody asked for it.
 */
fun tabFor(previous: Selection, current: Selection, tab: ShellTab): ShellTab? = when {
    current.channelId == null -> null
    current.dmMode ->
        ShellTab.Messages.takeIf { tab != it && (!previous.dmMode || previous.channelId != current.channelId) }
    previous.dmMode || (previous.channelId != null && previous.channelId != current.channelId) ->
        ShellTab.Servers.takeIf { tab != it }
    else -> null
}

/** The bar goes while a conversation has the screen, so the composer owns the bottom edge. */
fun tabsHidden(tab: ShellTab, connected: Boolean, serverPageDeep: Boolean, dmChatOpen: Boolean): Boolean = when (tab) {
    ShellTab.Servers -> connected && serverPageDeep
    ShellTab.Messages -> dmChatOpen
    ShellTab.You -> false
}
