package com.discordia.app.ui.guild

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DiscordImportLogicTest {
    @Test
    fun aBase64DataUrlDecodesAndAnythingElseDoesNot() {
        assertArrayEquals(byteArrayOf(1, 2, 3), dataUrlBytes("data:image/png;base64,AQID"))
        assertNull(dataUrlBytes("data:image/png,AQID"))
        assertNull(dataUrlBytes("https://cdn.discordapp.com/icons/1/a.png"))
        assertNull(dataUrlBytes("data:image/png;base64,***"))
        assertNull(dataUrlBytes("data:image/png;base64"))
    }

    @Test
    fun thePreviewDrawsTwentyFourEmojisThenCountsTheRest() {
        assertEquals(0, hiddenEmojis(3))
        assertEquals(0, hiddenEmojis(24))
        assertEquals(6, hiddenEmojis(30))
    }

    @Test
    fun aRoleWithoutAColourKeepsTheThemes() {
        assertEquals(0xFFE74C3CL, roleArgb("#e74c3c"))
        assertNull(roleArgb(null))
        assertNull(roleArgb("#fff"))
    }
}
