package com.gromi.app.ui.components

import com.gromi.app.ui.components.GnomeAvatar.HATS
import com.gromi.app.ui.components.GnomeAvatar.hatOf
import org.junit.Assert.assertEquals
import org.junit.Test

class GnomeAvatarTest {
    @Test
    fun thereAreEightHats() {
        assertEquals(8, HATS.size)
    }

    @Test
    fun aKeyPicksByItsFirstByteAndANameByItsBytes() {
        assertEquals(10 % HATS.size, hatOf("0a7f"))
        assertEquals(255 % HATS.size, hatOf("ffee"))
        assertEquals(hatOf("abcdef"), hatOf("ab"))
        assertEquals(('z'.code + 'o'.code + 'e'.code) % 256 % HATS.size, hatOf("zoe"))
        assertEquals(0, hatOf(""))
    }
}
