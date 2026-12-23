package io.github.untypequicode.looty.call

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CallLinkTest {
    private val ws = "11111111-1111-4111-8111-111111111111"
    private val id = "22222222-2222-4222-8222-222222222222"

    @Test fun pathsCarryTheRoomAndTitle() {
        val l = CallLink(ws, "page", id, "Point & suite été")
        assertTrue(l.valid)
        assertEquals("/w/$ws/call/page/$id?title=Point%20%26%20suite%20%C3%A9t%C3%A9", l.pathWithTitle)
        assertEquals("/api/calls/page/$id/people", l.peoplePath)
    }

    @Test fun anythingElseIsRefused() {
        assertFalse(CallLink(ws, "user", id, "").valid)
        assertFalse(CallLink(ws, "page", "../../login", "").valid)
        assertFalse(CallLink("", "page", id, "").valid)
    }

    @Test fun sameRoomIgnoresTheTitle() {
        val a = CallLink(ws, "page", id, "A")
        assertTrue(a.sameRoom(a.copy(title = "B")))
        assertFalse(a.sameRoom(a.copy(kind = "project")))
        assertFalse(a.sameRoom(null))
    }

    @Test fun onlyTheCallPageStaysInTheCallScreen() {
        assertTrue(CallLink.isCallPath("/w/$ws/call/page/$id"))
        assertFalse(CallLink.isCallPath("/login"))
        assertFalse(CallLink.isCallPath("/w/$ws/doc/$id"))
        assertFalse(CallLink.isCallPath(null))
    }
}
