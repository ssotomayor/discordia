package com.discordia.app.ui.shell

import com.discordia.app.model.Selection

/** The app's three places, in bar order. */
enum class ShellTab { Servers, Messages, You }

/** Where a change of selection made elsewhere (a notification, a profile's Message, an invite's Join) sends the shell. */
fun tabFor(previous: Selection, current: Selection, tab: ShellTab): ShellTab? = when {
    current.channelId == null -> null
    current.dmMode && (!previous.dmMode || previous.channelId != current.channelId) ->
        ShellTab.Messages.takeIf { tab != it }
    !current.dmMode && previous.dmMode -> ShellTab.Servers.takeIf { tab == ShellTab.Messages }
    else -> null
}

/** The bar goes while a conversation has the screen, so the composer owns the bottom edge. */
fun tabsHidden(tab: ShellTab, connected: Boolean, serverPageDeep: Boolean, dmChatOpen: Boolean): Boolean = when (tab) {
    ShellTab.Servers -> connected && serverPageDeep
    ShellTab.Messages -> dmChatOpen
    ShellTab.You -> false
}
