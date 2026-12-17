package com.gromi.app.ui.appearance

import com.gromi.app.theme.THEMES
import com.gromi.app.theme.parseHexColor
import com.gromi.app.theme.themeOf
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AccentColorTest {
    /** `rgb_hex_round_trips_and_invalid_values_are_refused`. */
    @Test
    fun rgbAndHexRoundTrip() {
        for (r in listOf(0, 51, 128, 224, 255)) {
            for (g in listOf(0, 40, 160, 255)) {
                for (b in listOf(0, 106, 200, 255)) {
                    val color = Hsv.of(r, g, b)
                    assertArrayEquals(intArrayOf(r, g, b), color.channels())
                    assertArrayEquals(intArrayOf(r, g, b), Hsv.parse(color.hex())!!.channels())
                }
            }
        }
        for (invalid in listOf("", "#fff", "#zzzzzz", "#fffffff", "#+00123", "#é1234", "#000000; color:red")) {
            assertNull(invalid, Hsv.parse(invalid))
            assertNull(invalid, parseHexColor(invalid))
        }
    }

    /** `palette_inputs_stage_locally_and_apply_emits_the_last_color_once`, and the invalid hex it refuses. */
    @Test
    fun aDraftAppliesOnlyWhenValidAndChanged() {
        val start = AccentDraft.start("#112233")
        assertFalse(start.canApply("#112233"))
        val bad = start.typed("#bad")
        assertFalse(bad.valid)
        assertFalse(bad.canApply("#112233"))
        val good = bad.typed("#AABBCC")
        assertEquals("#aabbcc", good.draft)
        assertEquals("#AABBCC", good.hex)
        assertTrue(good.canApply("#112233"))
    }

    /** `theme_default_accent_palette_disables_apply_until_edited` and `clearing_the_accent_is_also_staged_until_apply`. */
    @Test
    fun themeDefaultIsAChoiceToo() {
        val unset = AccentDraft.start(null)
        assertNull(unset.draft)
        assertFalse(unset.canApply(null))
        assertEquals("#c4174e", unset.hex)
        val cleared = AccentDraft.start("#224466").themeDefault()
        assertTrue(cleared.canApply("#224466"))
    }

    @Test
    fun anUnknownThemeIsBurrow() {
        assertEquals("burrow", themeOf("solarized").id)
        assertEquals(10, THEMES.size)
        assertTrue(THEMES.single { it.id == "meadow" }.light)
        assertFalse(THEMES.single { it.id == "burrow" }.light)
    }
}
