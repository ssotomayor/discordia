package com.discordia.app.ui.home

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.DirectoryAnswer
import com.discordia.app.model.GeoPoint
import com.discordia.app.model.PublicHost
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ConnectLogicTest {
    private val one = listOf("ws://rendezvous.example:7700")

    private fun entry(code: String, idle: Long = 0, location: GeoPoint? = null, name: String? = null) =
        PublicHost(code, name, null, idle, direct = false, location = location)

    @Test
    fun anUntouchedAddressDoesNotBeatACode() = assertEquals(JoinBy.Code, joinBy("", "purple-fox-42", one))

    @Test
    fun aTypedAddressBeatsACode() = assertEquals(JoinBy.Url, joinBy("ws://box.local:9000", "purple-fox-42", one))

    @Test
    fun blankSpaceIsNotAnAddress() = assertEquals(JoinBy.Code, joinBy("   ", "purple-fox-42", one))

    @Test
    fun aCodeWithoutADirectoryIsNotSubmittable() = assertEquals(JoinBy.Nothing, joinBy("", "purple-fox-42", emptyList()))

    @Test
    fun anEmptyFormHasNothingToSubmit() = assertEquals(JoinBy.Nothing, joinBy("", "", one))

    @Test
    fun aPickedHostIsAskedOfItsOwnRendezvousAndOnlyThatCode() {
        val two = listOf("ws://a", "ws://b")
        assertEquals("ws://b", codeRendezvous("fox", Picked("ws://b", "fox"), two))
        assertNull(codeRendezvous("owl", Picked("ws://b", "fox"), two))
        assertEquals("ws://a", codeRendezvous("owl", null, listOf("ws://a")))
    }

    @Test
    fun oneCodeOnTwoRendezvousIsTwoHosts() {
        val (hosts, failed) = merge(
            listOf(
                DirectoryAnswer("ws://a", listOf(entry("fox"), entry("owl")), null),
                DirectoryAnswer("ws://down", null, "fetch: refused"),
                DirectoryAnswer("ws://b", listOf(entry("fox")), null),
            ),
        )
        assertEquals(listOf("ws://a fox", "ws://a owl", "ws://b fox"), hosts.map { it.key })
        assertEquals(listOf("ws://down" to "fetch: refused"), failed)
    }

    @Test
    fun theSelectedRowIsOnThePickedRendezvousWhenThatIsKnown() {
        val list = listOf(Listed("ws://a", entry("fox")), Listed("ws://b", entry("fox")))
        assertEquals("ws://b fox", selectedKey(list, "fox", "ws://b"))
        assertEquals("ws://a fox", selectedKey(list, "fox", null))
        assertNull(selectedKey(list, "owl", null))
    }

    @Test
    fun freshnessSaysWhenItLastAnswered() {
        assertEquals(Freshness(StringKey("active now"), null, true), freshness(25))
        assertEquals(Freshness(StringKey("active {0}s ago"), "44", true), freshness(44))
        assertEquals(Freshness(StringKey("quiet {0}m"), "0", false), freshness(45))
        assertEquals(Freshness(StringKey("quiet {0}m"), "59", false), freshness(3599))
        assertEquals(Freshness(StringKey("quiet {0}h"), "2", false), freshness(7300))
    }

    @Test
    fun twoLettersTellRowsApart() {
        assertEquals("FG", initials("Friday Game Night"))
        assertEquals("S", initials("sambaroom"))
        assertEquals("L2", initials("lab-2"))
        assertEquals("", initials("--"))
    }

    @Test
    fun onlyAHostThatSaidWhereGetsAPin() {
        val list = listOf(
            Listed("wss://r.example", entry("fox", idle = 10, location = GeoPoint(38.7, -9.1), name = "Fox Den")),
            Listed("wss://r.example", entry("owl", idle = 50)),
        )
        val pins = pinsOf(list)
        assertEquals(1, pins.size)
        assertEquals("wss://r.example fox", pins[0].code)
        assertEquals("Fox Den · r.example", pins[0].label)
        assertTrue(pins[0].fresh)
    }

    @Test
    fun theListSaysWhyItIsEmpty() {
        assertEquals(DirectoryState.Loading, directoryState(null, 2))
        val down = DirectoryAnswer("ws://a", null, "x")
        assertEquals(DirectoryState.Unreachable, directoryState(listOf(down, down.copy(rendezvous = "ws://b")), 2))
        assertEquals(DirectoryState.Empty, directoryState(listOf(down, DirectoryAnswer("ws://b", emptyList(), null)), 2))
        assertEquals(DirectoryState.Listed, directoryState(listOf(DirectoryAnswer("ws://b", listOf(entry("fox")), null)), 1))
    }

    @Test
    fun theFirstParagraphExplainsAndTheRestIsDiagnostics() {
        assertEquals("Couldn't reach it." to "quic: timed out\nroute: x", splitDiagnostics("Couldn't reach it.\n\nquic: timed out\nroute: x"))
        assertEquals("Just this." to "", splitDiagnostics("Just this."))
        assertFalse(splitDiagnostics("a\nb").second.isNotEmpty())
    }
}
