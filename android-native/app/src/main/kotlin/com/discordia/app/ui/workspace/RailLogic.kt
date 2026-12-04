package com.discordia.app.ui.workspace

import com.discordia.app.model.Guild

enum class GuildMenuItem { Invite, Accent, Settings, Integrations, Mute, Default, Transfer, Delete, Leave }

/** A system guild (no owner) has a sheet only for an operator, or for whoever may add its channels: New channel lives there. */
fun hasGuildMenu(guild: Guild, operator: Boolean): Boolean = guild.ownerPubkey.isNotEmpty() || operator || guild.can.manageChannels

/** What the guild sheet offers, each under its condition. */
fun guildMenuItems(guild: Guild): List<GuildMenuItem> = buildList {
    val system = guild.ownerPubkey.isEmpty()
    if (guild.can.invite) add(GuildMenuItem.Invite)
    if (guild.can.manageGuild) add(GuildMenuItem.Accent)
    // Roles is a page of the settings, so whoever may only manage roles still needs the way in.
    if (guild.can.manageGuild || guild.can.manageRoles) add(GuildMenuItem.Settings)
    if (guild.can.manageGuild) add(GuildMenuItem.Integrations)
    add(GuildMenuItem.Mute)
    if (guild.can.canBeDefault) add(GuildMenuItem.Default)
    if (guild.can.owner && !system) add(GuildMenuItem.Transfer)
    if (guild.can.canDelete) {
        add(GuildMenuItem.Delete)
    } else if (!guild.can.owner && !system) {
        add(GuildMenuItem.Leave)
    }
}

/** `guild_accent_to_apply` (trap 21): off in DMs and under `keep_my_accent`; null inherits. */
fun guildAccentToApply(dmMode: Boolean, keepMyAccent: Boolean, guildAccent: Long?): Long? =
    if (dmMode || keepMyAccent) null else guildAccent

/** `server_rail::initials`: first letters of the alphanumeric words, at most two. */
fun serverInitials(name: String): String =
    name.split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }.take(2)
        .joinToString("") { it.substring(0, Character.charCount(it.codePointAt(0))) }
        .uppercase()
