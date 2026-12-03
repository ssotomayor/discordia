package com.discordia.app.nav

import com.discordia.app.nav.BackPriority.CONTENT
import com.discordia.app.nav.BackPriority.IMAGE_VIEWER
import com.discordia.app.nav.BackPriority.OVERLAY
import com.discordia.app.nav.BackPriority.SCREEN
import com.discordia.app.nav.BackPriority.SETTINGS
import com.discordia.app.nav.BackPriority.SOCIAL_CHAT
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BackStackTest {
    private val stack = BackStack()
    private val log = mutableListOf<String>()

    private fun handler(name: String): () -> Unit = { log += name }

    private fun back(): String? {
        log.clear()
        stack.current()?.invoke()
        return log.singleOrNull()
    }

    @Test
    fun settingsThenSocialChatThenHomeThenSystemBack() {
        stack.set(SCREEN, 1, handler("home"))
        stack.set(SOCIAL_CHAT, 2, handler("social list"))
        stack.set(SETTINGS, 3, handler("close settings"))
        assertEquals("close settings", back())
        stack.set(SETTINGS, 3, null)
        assertEquals("social list", back())
        stack.set(SOCIAL_CHAT, 2, null)
        assertEquals("home", back())
        stack.set(SCREEN, 1, null)
        assertNull(stack.current())
    }

    @Test
    fun serverContentReturnsToChannelsBeforeOrderedDisconnect() {
        stack.set(SCREEN, 4, handler("ordered disconnect"))
        stack.set(CONTENT, 5, handler("channels"))
        assertEquals("channels", back())
        stack.set(CONTENT, 5, null)
        assertEquals("ordered disconnect", back())
        stack.set(SCREEN, 4, null)
        assertNull(stack.current())
    }

    @Test
    fun theImageViewerOutranksSettingsAndAnOverlayOutranksContent() {
        stack.set(CONTENT, stack.newId(), handler("channels"))
        val menu = stack.newId()
        stack.set(OVERLAY, menu, handler("close menu"))
        stack.set(SETTINGS, stack.newId(), handler("close settings"))
        stack.set(IMAGE_VIEWER, stack.newId(), handler("close image"))
        assertEquals(listOf(100, 200, 300, 500, 1000, 1001), listOf(SCREEN, CONTENT, SOCIAL_CHAT, OVERLAY, SETTINGS, IMAGE_VIEWER))
        assertEquals("close image", back())
    }

    @Test
    fun amongEqualPrioritiesTheLastRegisteredWins() {
        val first = stack.newId()
        val second = stack.newId()
        stack.set(SETTINGS, second, handler("second"))
        stack.set(SETTINGS, first, handler("first"))
        assertEquals("second", back())
        stack.set(SETTINGS, second, null)
        assertEquals("first", back())
    }

    @Test
    fun replacingAHandlerKeepsItsPlaceAndChangesAreReported() {
        var changes = 0
        stack.onChange = { changes++ }
        val id = stack.newId()
        stack.set(OVERLAY, id, handler("old"))
        stack.set(OVERLAY, id, handler("new"))
        assertEquals("new", back())
        stack.set(OVERLAY, id, null)
        assertNull(stack.current())
        assertEquals(3, changes)
    }
}
