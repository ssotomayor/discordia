package com.discordia.app.ui.guild

import com.discordia.app.model.GuildTab
import com.discordia.app.model.TabInfo

/** Kilobytes as megabytes, exactly: 2097 is "2.097" and 10000 is "10". The server's kilobyte is 1000 bytes. */
fun mbText(kb: Long): String {
    val rest = (kb % 1000).toString().padStart(3, '0').trimEnd('0')
    return if (rest.isEmpty()) (kb / 1000).toString() else "${kb / 1000}.$rest"
}

/** Files & retention sits after Access for whoever may manage the guild; the core lists every other page. */
fun withFilesPage(tabs: List<TabInfo>, files: TabInfo, manage: Boolean): List<TabInfo> {
    if (!manage) return tabs
    val after = tabs.indexOfFirst { it.tab == GuildTab.Access }
    return tabs.toMutableList().apply { add(after + 1, files) }
}

/** The index's marks: retention is drawn on Files though the core counts it under Moderation. */
fun unsavedPages(unsaved: List<GuildTab>): List<GuildTab> =
    unsaved.map { if (it == GuildTab.Moderation) GuildTab.Files else it }.distinct()
