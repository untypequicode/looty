package io.github.untypequicode.looty.ui

import io.github.untypequicode.looty.ui.Appearance.Level
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class AppearanceTest {
    /** Mêmes cas que le site et le serveur (dossier du module : android/app). */
    @Test fun levelsResolveAsOnTheWebsite() {
        val cases = Json.parseToJsonElement(File("../../frontend/tests/fixtures/appearance-cases.json").readText()).jsonArray
        fun JsonElement.text(key: String) = (this as? JsonObject)?.get(key)?.jsonPrimitive?.content
        for (c in cases) {
            val levels = c.jsonObject.getValue("levels").jsonArray.map { l -> Level(l.text("theme"), l.text("accent")) }
            val r = Appearance.resolve(levels[0], levels[1], levels[2], levels[3])
            assertEquals(c.text("why"), Appearance.Resolved(c.text("theme")!!, c.text("accent")!!), r)
        }
    }

    @Test fun modeIsValidated() {
        assertEquals("dark", Appearance.cleanMode("dark"))
        assertEquals(null, Appearance.cleanMode("sepia"))
        assertEquals(null, Appearance.cleanMode(null))
    }

    @Test fun catalogueCoversEveryThemeAndAccent() {
        for (t in Appearance.THEMES) { assertTrue(t, t in ThemeCatalogue.palettes); assertTrue(t, t in ThemeCatalogue.radii) }
        for (a in Appearance.ACCENTS.filter { it != "theme" }) assertTrue(a, a in ThemeCatalogue.accents)
    }

    @Test fun overBlendsTranslucentColours() {
        assertEquals(0xFF808080L, Appearance.over(0x80FFFFFFL, 0xFF000000L))
        assertEquals(0xFFFFFFFFL, Appearance.over(0xFFFFFFFFL, 0xFF000000L))
        assertEquals(0xFF000000L, Appearance.over(0x00FFFFFFL, 0xFF000000L))
    }

    /** Widgets : le rouge « en retard » reste lisible sur leur fond, dans chaque thème, mode et style (#567). */
    @Test fun widgetRedIsReadableEverywhere() {
        for (theme in Appearance.THEMES) for (dark in listOf(false, true)) {
            val p = Appearance.palette(theme, "theme", dark)
            val other = Appearance.palette(theme, "theme", !dark)
            for ((style, red, bg) in listOf(Triple("tonal", p.red, p.column), Triple("surface", p.red, p.card), Triple("contrast", other.red, p.text))) {
                val c = Appearance.readable(red, bg)
                assertTrue("$theme/$dark/$style", Appearance.contrast(c, bg) >= 4.5)
                // Encore rouge : la composante rouge domine nettement.
                val (r, g, b) = Triple((c shr 16) and 0xFF, (c shr 8) and 0xFF, c and 0xFF)
                assertTrue("$theme/$dark/$style hue ${c.toString(16)}", r > g + 40 && r > b + 20)
            }
        }
    }

    @Test fun readableColoursAreLeftAlone() {
        assertEquals(0xFF000000L, Appearance.readable(0xFF000000L, 0xFFFFFFFFL))
    }

    /** onPrimary sur primary, onSurface et onSurfaceVariant sur le fond : au moins 4,5:1 partout. */
    @Test fun contrastIsAtLeast4_5ForEveryThemeModeAndAccent() {
        val failures = mutableListOf<String>()
        for (theme in Appearance.THEMES) for (dark in listOf(false, true)) for (accent in Appearance.ACCENTS) {
            val p = Appearance.palette(theme, accent, dark)
            val where = "$theme/${if (dark) "dark" else "light"}/$accent"
            fun check(name: String, fg: Long, bg: Long) {
                val c = Appearance.contrast(fg, bg)
                if (c < 4.5) failures += "$where $name %.2f".format(c)
            }
            check("onPrimary/primary", p.onAccent, p.accent)
            check("onSurface/background", p.text, p.bg)
            check("onSurfaceVariant/background", p.text2, p.bg)
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }
}
