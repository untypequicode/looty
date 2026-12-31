package io.github.untypequicode.looty.ui

/**
 * Apparence : thème et couleur d'accent, résolus comme sur le web (frontend/app/utils/appearance.ts).
 * Kotlin pur (sans Android), pour être testé tel quel.
 */
object Appearance {
    val THEMES = listOf("nocturne", "sumi", "grille", "metro", "cocon", "riso", "surligneur", "departs", "tampon", "graphite")
    val ACCENTS = listOf("theme", "indigo", "orange", "bleu", "vert", "jaune", "noir")
    const val BUILT_IN_THEME = "nocturne"
    const val BUILT_IN_ACCENT = "indigo"

    fun isTheme(v: String?) = v != null && v in THEMES
    fun isAccent(v: String?) = v != null && v in ACCENTS

    /** Un niveau de choix (personne, espace ou instance) : une valeur absente ou inconnue est ignorée. */
    data class Level(val theme: String? = null, val accent: String? = null)
    data class Resolved(val theme: String, val accent: String)

    /**
     * Le niveau le plus proche gagne : la personne dans l'espace, la personne partout, l'espace, l'instance, puis le
     * thème intégré. Le serveur rend déjà ce résultat avec chaque espace ; ce calcul sert hors ligne et juste après un choix.
     */
    fun resolve(member: Level?, account: Level?, workspace: Level?, instance: Level?): Resolved {
        val levels = listOf(member, account, workspace, instance)
        return Resolved(
            theme = levels.map { it?.theme }.firstOrNull { isTheme(it) } ?: BUILT_IN_THEME,
            accent = levels.map { it?.accent }.firstOrNull { isAccent(it) } ?: BUILT_IN_ACCENT,
        )
    }

    /** « system », « light » ou « dark » ; toute autre valeur est ignorée. */
    fun cleanMode(v: String?) = v?.takeIf { it == "system" || it == "light" || it == "dark" }

    /** Compose [fg] (ARGB, éventuellement translucide) sur [bg] opaque. */
    fun over(fg: Long, bg: Long): Long {
        val a = ((fg shr 24) and 0xFF) / 255.0
        fun ch(shift: Int) = Math.round((((fg shr shift) and 0xFF) * a + ((bg shr shift) and 0xFF) * (1 - a))).toLong()
        return 0xFF000000L or (ch(16) shl 16) or (ch(8) shl 8) or ch(0)
    }

    private fun lum(c: Long): Double {
        fun f(shift: Int): Double { val x = ((c shr shift) and 0xFF) / 255.0; return if (x <= 0.03928) x / 12.92 else Math.pow((x + 0.055) / 1.055, 2.4) }
        return 0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
    }

    /** Rapport de contraste WCAG entre deux couleurs opaques. */
    fun contrast(a: Long, b: Long): Double {
        val x = lum(a); val y = lum(b)
        return (maxOf(x, y) + 0.05) / (minOf(x, y) + 0.05)
    }

    /**
     * [c] assombrie ou éclaircie, juste assez pour atteindre [min] sur [bg] : la teinte du thème reste reconnaissable.
     * Une couleur déjà lisible est rendue telle quelle.
     */
    fun readable(c: Long, bg: Long, min: Double = 4.5): Long {
        if (contrast(c, bg) >= min) return c
        val to = if (contrast(0xFF000000L, bg) >= contrast(0xFFFFFFFFL, bg)) 0x000000L else 0xFFFFFFL
        for (i in 1..50) {
            val mixed = over(((i * 255L / 50) shl 24) or to, c)
            if (contrast(mixed, bg) >= min) return mixed
        }
        return 0xFF000000L or to
    }

    /** Palette effective : celle du thème, l'accent (hors « theme ») remplaçant les couleurs d'accent comme sur le web. */
    fun palette(theme: String, accent: String, dark: Boolean): Palette {
        val pair = ThemeCatalogue.palettes[theme] ?: ThemeCatalogue.palettes.getValue(BUILT_IN_THEME)
        val p = if (dark) pair.second else pair.first
        val a = ThemeCatalogue.accents[accent]?.let { if (dark) it.second else it.first } ?: return p
        return p.copy(accent = a.accent, onAccent = a.onAccent, accentSoft = over(a.soft, p.bg), accentText = a.text)
    }

    fun radii(theme: String): Radii = ThemeCatalogue.radii[theme] ?: ThemeCatalogue.radii.getValue(BUILT_IN_THEME)
}
