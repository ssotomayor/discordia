package com.discordia.app.ui.workspace

import com.discordia.app.model.LevelTier
import com.discordia.app.model.Leveling
import com.discordia.app.model.Member
import com.discordia.app.model.MemberAbilities
import com.discordia.app.model.MemberSort
import com.discordia.app.model.Role
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MemberLogicTest {
    private val admin = Role("admin", "Admin", null, 0)
    private val mod = Role("mod", "Mod", null, 1)
    private val roles = listOf(mod, admin)

    private fun member(name: String, online: Boolean = true, roles: List<String> = emptyList(), xp: Long = 0) =
        Member(name, name, online, mobile = false, bot = false, roles = roles, xp = xp)

    private fun names(list: List<Member>) = list.map { it.name }

    @Test
    fun theTopRoleIsTheOneWithTheLowestPosition() {
        assertEquals(admin, topRole(member("a", roles = listOf("mod", "admin")), roles))
        assertNull(topRole(member("a"), roles))
    }

    @Test
    fun onlineFirstThenByTheGuildsChosenOrder() {
        val people = listOf(
            member("Zoe", xp = 10),
            member("adam", xp = 300),
            member("bea", online = false, xp = 900),
            member("Carl", xp = 300),
        )
        assertEquals(listOf("adam", "Carl", "Zoe", "bea"), names(sortMembers(people, Leveling(), roles)))
        assertEquals(listOf("adam", "Carl", "Zoe", "bea"), names(sortMembers(people, Leveling(memberSort = MemberSort.Level), roles)))
        val tiers = Leveling(memberSort = MemberSort.Rank, tiers = listOf(LevelTier(100, "Ranked")))
        val ranked = listOf(member("low", xp = 50), member("high", xp = 150), member("top", xp = 120))
        assertEquals(listOf("high", "top", "low"), names(sortMembers(ranked, tiers, roles)))
    }

    // `online_members_are_grouped_under_their_top_role_in_order`.
    @Test
    fun onlineMembersAreGroupedUnderTheirTopRoleInOrder() {
        val rules = Leveling(memberSort = MemberSort.Role)
        val people = listOf(
            member("none"),
            member("m1", roles = listOf("mod")),
            member("a1", roles = listOf("admin", "mod")),
            member("m2", roles = listOf("mod")),
            member("off", online = false, roles = listOf("admin")),
        )
        val sections = memberSections(sortMembers(people, rules, roles), rules, roles)
        assertEquals(listOf("admin", "mod", "online"), sections.online.map { it.key })
        assertEquals(listOf(listOf("a1"), listOf("m1", "m2"), listOf("none")), sections.online.map { names(it.members) })
        assertEquals(admin, sections.online[0].role)
        assertEquals(listOf("off"), names(sections.offline))
        assertEquals(4, sections.onlineCount)
    }

    // `online_members_are_grouped_under_their_rank`.
    @Test
    fun onlineMembersAreGroupedUnderTheirRank() {
        val rules = Leveling(
            memberSort = MemberSort.Rank,
            tiers = listOf(LevelTier(50, "Reader", emoji = "📖"), LevelTier(200, "Critic")),
        )
        val people = listOf(member("new", xp = 5), member("r", xp = 60), member("c", xp = 250), member("r2", xp = 90))
        val sections = memberSections(sortMembers(people, rules, roles), rules, roles)
        assertEquals(listOf("rank-200", "rank-50", "online"), sections.online.map { it.key })
        assertEquals("📖", sections.online[1].tier?.emoji)
        assertEquals(listOf("r2", "r"), names(sections.online[1].members))
        assertNull(sections.online[2].tier)
    }

    @Test
    fun ranksTurnedOffMeanOneOnlineRun() {
        val rules = Leveling(enabled = false, memberSort = MemberSort.Rank, tiers = listOf(LevelTier(50, "Reader")))
        val sections = memberSections(listOf(member("a", xp = 60), member("b")), rules, roles)
        assertEquals(listOf("online"), sections.online.map { it.key })
        assertTrue(memberSections(listOf(member("x", online = false)), Leveling(), roles).online.isEmpty())
    }

    @Test
    fun theMenuOffersOnlyWhatTheCoreAllows() {
        val plain = member("p")
        assertFalse(opensMemberMenu(plain))
        assertEquals(emptyList<MemberMenuItem>(), memberMenuItems(plain, guildHasRoles = true))
        val all = plain.copy(can = MemberAbilities(kick = true, ban = true, roles = true, disconnect = true, adjustXp = true))
        assertTrue(opensMemberMenu(all))
        assertEquals(
            "Disconnect waits for a call here",
            listOf(MemberMenuItem.Roles, MemberMenuItem.AdjustXp, MemberMenuItem.Kick, MemberMenuItem.Ban),
            memberMenuItems(all, guildHasRoles = true),
        )
        assertEquals(MemberMenuItem.entries.toList(), memberMenuItems(all.copy(inCall = true), guildHasRoles = true))
        assertEquals(listOf(MemberMenuItem.AdjustXp, MemberMenuItem.Kick, MemberMenuItem.Ban), memberMenuItems(all, guildHasRoles = false))
        assertTrue("a disconnect alone still opens it", opensMemberMenu(plain.copy(can = MemberAbilities(disconnect = true))))
    }

    @Test
    fun addTakesAnyWholeNumberAndSetNoNegative() {
        assertEquals(XpEntry(-5, null), xpEntry(" -5 "))
        assertEquals(XpEntry(12, 12), xpEntry("12"))
        assertEquals(XpEntry(null, null), xpEntry("1.5"))
        assertEquals(XpEntry(null, null), xpEntry(""))
    }

    @Test
    fun theAccessListIsPeopleWithTheChosenFirst() {
        val bot = member("bot").copy(bot = true)
        val people = listOf(member("zed"), member("amy"), bot, member("Bob"))
        assertEquals(listOf("zed", "amy", "Bob"), names(accessCandidates(people, listOf("zed"), "")))
        assertEquals(listOf("Bob"), names(accessCandidates(people, emptyList(), " BO ")))
        assertEquals(listOf("amy"), names(accessCandidates(people, emptyList(), "am")))
    }
}
