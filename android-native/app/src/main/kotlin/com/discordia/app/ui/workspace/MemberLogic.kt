package com.discordia.app.ui.workspace

import com.discordia.app.model.LevelTier
import com.discordia.app.model.Leveling
import com.discordia.app.model.Member
import com.discordia.app.model.MemberSort
import com.discordia.app.model.Role

/** `state::top_role`: the held role with the lowest position. */
fun topRole(member: Member, roles: List<Role>): Role? =
    roles.filter { it.id in member.roles }.minByOrNull { it.position }

/** `members_of`: online first, then the guild's chosen order (trap 20), then the username. */
fun sortMembers(members: List<Member>, rules: Leveling, roles: List<Role>): List<Member> {
    val online = compareByDescending<Member> { it.online }
    val byName = compareBy<Member> { it.username.lowercase() }
    val order = when (rules.memberSort) {
        MemberSort.Name -> online.then(byName)
        MemberSort.Level -> online.thenByDescending { it.xp }.then(byName)
        MemberSort.Rank -> online
            .thenByDescending { rules.tierIndex(it.xp) ?: -1 }
            .thenByDescending { it.xp }
            .then(byName)
        // The id breaks a tie in position, so a role's members stay together.
        MemberSort.Role -> online
            .thenBy { topRole(it, roles)?.position ?: Int.MAX_VALUE }
            .thenBy { topRole(it, roles)?.id.orEmpty() }
            .then(byName)
    }
    return members.sortedWith(order)
}

/** One heading and its run; [role] or [tier] names it, neither means the plain Online run. */
data class MemberGroup(val key: String, val role: Role?, val tier: LevelTier?, val members: List<Member>)

data class MemberSections(val online: List<MemberGroup>, val offline: List<Member>, val onlineCount: Int)

/**
 * `GuildMembersPanel`: online runs under their top role or rank when the guild sorts that way,
 * one Online run otherwise; everyone offline in one section. [sorted] is [sortMembers]' output.
 */
fun memberSections(sorted: List<Member>, rules: Leveling, roles: List<Role>): MemberSections {
    val (online, offline) = sorted.partition { it.online }
    val byRole = rules.memberSort == MemberSort.Role
    val byRank = rules.memberSort == MemberSort.Rank && rules.enabled
    val groups = when {
        byRank -> runs(online) { rules.tierAt(it.xp)?.xp }.map { (tierXp, run) ->
            MemberGroup(if (tierXp == null) "online" else "rank-$tierXp", null, rules.tierAt(run.first().xp), run)
        }
        byRole -> runs(online) { topRole(it, roles)?.id }.map { (id, run) ->
            MemberGroup(id ?: "online", if (id == null) null else topRole(run.first(), roles), null, run)
        }
        online.isEmpty() -> emptyList()
        else -> listOf(MemberGroup("online", null, null, online))
    }
    return MemberSections(groups, offline, online.size)
}

/** `group_by_top_role` and `group_by_rank`: consecutive runs of the same key. */
private fun <K> runs(members: List<Member>, keyOf: (Member) -> K): List<Pair<K, List<Member>>> {
    val out = mutableListOf<Pair<K, MutableList<Member>>>()
    for (member in members) {
        val key = keyOf(member)
        val last = out.lastOrNull()
        if (last != null && last.first == key) last.second += member else out += key to mutableListOf(member)
    }
    return out
}

enum class MemberMenuItem { Roles, AdjustXp, Disconnect, Kick, Ban }

/** `on_context`: a row with nothing to offer opens no menu. */
fun opensMemberMenu(member: Member): Boolean =
    member.can.kick || member.can.ban || member.can.roles || member.can.disconnect || member.can.adjustXp

/** `MemberMenuPopover`'s items in its order; Disconnect only while they are in a call here. */
fun memberMenuItems(member: Member, guildHasRoles: Boolean): List<MemberMenuItem> = buildList {
    if (member.can.roles && guildHasRoles) add(MemberMenuItem.Roles)
    if (member.can.adjustXp) add(MemberMenuItem.AdjustXp)
    if (member.can.disconnect && member.inCall) add(MemberMenuItem.Disconnect)
    if (member.can.kick) add(MemberMenuItem.Kick)
    if (member.can.ban) add(MemberMenuItem.Ban)
}

/** `XpAdjust`: Add takes any whole number, Set only one that is not negative. */
data class XpEntry(val add: Long?, val set: Long?)

fun xpEntry(amount: String): XpEntry {
    val trimmed = amount.trim()
    val delta = trimmed.toLongOrNull()
    return XpEntry(delta, delta?.takeIf { it >= 0 })
}
