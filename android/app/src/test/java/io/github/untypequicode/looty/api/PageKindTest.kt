package io.github.untypequicode.looty.api

import kotlinx.serialization.json.Json
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PageKindTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test fun slidesPageIsDetected() {
        val p = json.decodeFromString<Page>("""{"id":"a","title":"Deck","default_view":"slides","canvas_count":0}""")
        assertTrue(p.isSlides)
    }

    @Test fun portalOpensInTheWebInterface() {
        val p = json.decodeFromString<Page>("""{"id":"a","title":"L2","default_view":"portal"}""")
        assertTrue(p.isPortal && p.opensInWeb && !p.isSlides)
        assertFalse(json.decodeFromString<Page>("""{"id":"a","default_view":"canvas"}""").opensInWeb)
    }

    @Test fun textAndCanvasPagesAreNotSlides() {
        assertFalse(json.decodeFromString<Page>("""{"id":"a","default_view":"doc"}""").isSlides)
        assertFalse(json.decodeFromString<Page>("""{"id":"a","default_view":"canvas"}""").isSlides)
        assertFalse(json.decodeFromString<Page>("""{"id":"a"}""").isSlides)
    }
}
