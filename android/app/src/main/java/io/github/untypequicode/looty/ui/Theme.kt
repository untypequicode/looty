package io.github.untypequicode.looty.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import io.github.untypequicode.looty.ui.Appearance.Level

/**
 * Apparence choisie et résolue, gardée sur l'appareil pour que l'application s'ouvre dans les bonnes
 * couleurs sans réseau :
 * - [mode] : « system », « light » ou « dark » choisi sur cet appareil (null : jamais choisi, le défaut de l'instance s'applique) ;
 * - [look] et [accent] : thème et accent résolus (personne dans l'espace › espace › instance › intégré) ;
 * - [phoneColors] : couleurs du téléphone (Material You, Android 12+) à la place du thème Looty.
 */
object AppTheme {
    private const val FILE = "looty"
    var mode by mutableStateOf<String?>(null); private set
    var instanceMode by mutableStateOf("system"); private set
    var look by mutableStateOf(Appearance.BUILT_IN_THEME); private set
    var accent by mutableStateOf(Appearance.BUILT_IN_ACCENT); private set
    var phoneColors by mutableStateOf(false); private set
    var member by mutableStateOf(Level()); private set
    private var loaded = false
    private var instance = Level()
    private var workspace = Level()
    private var wsId: String? = null

    private fun sp(ctx: Context) = ctx.applicationContext.getSharedPreferences(FILE, 0)

    /** Relit l'apparence gardée (une seule fois par processus). */
    fun load(ctx: Context): String? {
        if (!loaded) {
            val p = sp(ctx)
            mode = Appearance.cleanMode(p.getString("theme", null))
            instanceMode = Appearance.cleanMode(p.getString("ap_inst_mode", null)) ?: "system"
            look = p.getString("look", null)?.takeIf { Appearance.isTheme(it) } ?: Appearance.BUILT_IN_THEME
            accent = p.getString("accent", null)?.takeIf { Appearance.isAccent(it) } ?: Appearance.BUILT_IN_ACCENT
            phoneColors = p.getBoolean("phone_colors", false)
            instance = Level(p.getString("ap_inst_theme", null), p.getString("ap_inst_accent", null))
            loaded = true
        }
        return mode
    }

    /** Mode effectif : le choix de l'appareil, sinon le défaut de l'instance. */
    fun effectiveMode(): String = mode ?: instanceMode

    fun set(ctx: Context, m: String) { load(ctx); mode = m; sp(ctx).edit().putString("theme", m).apply() }
    fun setPhoneColors(ctx: Context, on: Boolean) { load(ctx); phoneColors = on; sp(ctx).edit().putBoolean("phone_colors", on).apply() }

    /** Défauts de l'instance (`appearance` de GET /api/settings). */
    fun setInstance(ctx: Context, theme: String?, accent: String?, mode: String?) {
        load(ctx)
        instance = Level(theme, accent)
        instanceMode = Appearance.cleanMode(mode) ?: instanceMode
        sp(ctx).edit().putString("ap_inst_theme", theme).putString("ap_inst_accent", accent).putString("ap_inst_mode", instanceMode).apply()
        recompute(ctx)
    }

    /** Choix de l'espace ouvert ; le choix gardé de la personne dans cet espace est repris tout de suite. */
    fun setWorkspace(ctx: Context, id: String, theme: String?, accent: String?) {
        load(ctx)
        wsId = id
        workspace = Level(theme, accent)
        val raw = sp(ctx).getString("ap_member_$id", null)?.split("|")
        member = Level(raw?.getOrNull(0)?.ifEmpty { null }, raw?.getOrNull(1)?.ifEmpty { null })
        recompute(ctx)
    }

    /** Choix de la personne dans l'espace [id] (GET/PATCH /api/workspaces/{id}/prefs). */
    fun setMember(ctx: Context, id: String, theme: String?, accent: String?) {
        load(ctx)
        sp(ctx).edit().putString("ap_member_$id", "${theme.orEmpty()}|${accent.orEmpty()}").apply()
        if (id == wsId) { member = Level(theme, accent); recompute(ctx) }
    }

    private fun recompute(ctx: Context) {
        val r = Appearance.resolve(member, workspace, instance)
        look = r.theme; accent = r.accent
        sp(ctx).edit().putString("look", r.theme).putString("accent", r.accent).apply()
    }
}

/** Couleurs Material 3 d'une palette du catalogue (jetons du web : voir ThemeCatalogue). */
fun lootyColorScheme(p: Palette): ColorScheme {
    val bg = Color(p.bg)
    val accent = Color(p.accent); val onAccent = Color(p.onAccent)
    val soft = Color(p.accentSoft); val accentText = Color(p.accentText)
    val onRed = if (Appearance.contrast(0xFFFFFFFFL, p.red) >= Appearance.contrast(0xFF000000L, p.red)) Color.White else Color.Black
    val errorContainer = Color(Appearance.over((0x26L shl 24) or (p.red and 0xFFFFFFL), p.bg))
    return ColorScheme(
        primary = accent, onPrimary = onAccent, primaryContainer = soft, onPrimaryContainer = accentText,
        inversePrimary = accentText,
        secondary = accent, onSecondary = onAccent, secondaryContainer = soft, onSecondaryContainer = accentText,
        tertiary = accent, onTertiary = onAccent, tertiaryContainer = soft, onTertiaryContainer = accentText,
        background = bg, onBackground = Color(p.text),
        surface = bg, onSurface = Color(p.text),
        surfaceVariant = Color(p.hover), onSurfaceVariant = Color(p.text2),
        surfaceTint = accent,
        inverseSurface = Color(p.text), inverseOnSurface = bg,
        error = Color(p.red), onError = onRed, errorContainer = errorContainer, onErrorContainer = Color(p.text),
        outline = Color(p.borderStrong), outlineVariant = Color(p.border),
        scrim = Color.Black,
        surfaceBright = Color(p.elevated), surfaceDim = bg,
        surfaceContainerLowest = bg, surfaceContainerLow = Color(p.sidebar), surfaceContainer = Color(p.card),
        surfaceContainerHigh = Color(p.elevated), surfaceContainerHighest = Color(p.column),
        primaryFixed = soft, primaryFixedDim = accent, onPrimaryFixed = accentText, onPrimaryFixedVariant = accentText,
        secondaryFixed = soft, secondaryFixedDim = accent, onSecondaryFixed = accentText, onSecondaryFixedVariant = accentText,
        tertiaryFixed = soft, tertiaryFixedDim = accent, onTertiaryFixed = accentText, onTertiaryFixedVariant = accentText,
    )
}

/** Formes du thème (rayons du web). */
fun lootyShapes(theme: String): Shapes {
    val r = Appearance.radii(theme)
    return Shapes(
        extraSmall = RoundedCornerShape((r.sm / 2).coerceAtLeast(1).dp), small = RoundedCornerShape(r.sm.dp),
        medium = RoundedCornerShape(r.md.dp), large = RoundedCornerShape(r.lg.dp), extraLarge = RoundedCornerShape(r.xl.dp),
    )
}

/** Police des heures, compteurs et identifiants du thème (`--font-mono` du web) ; lue par [monoStyle]. */
val LocalMonoFamily = staticCompositionLocalOf<FontFamily> { FontFamily.Monospace }

/** Style de titre d'un thème : famille, graisse, chasse (em) et taille de grand titre d'écran (`--display`, `--ph-w`, `--ph-fs` du mock-up). */
private class DisplaySpec(val family: FontFamily, val weight: Int, val tracking: Float = 0f, val size: Int = 26)

private fun displaySpec(theme: String) = when (theme) {
    "sumi" -> DisplaySpec(FontFamily.Serif, 600, size = 28)
    "surligneur" -> DisplaySpec(FontFamily.Serif, 600, size = 30)
    "grille" -> DisplaySpec(FontFamily.SansSerif, 600, -0.01f, 30)
    "metro" -> DisplaySpec(FontFamily.SansSerif, 800)
    // Départs : police condensée sur le web, ici la police système en gras avec la même chasse.
    "departs" -> DisplaySpec(FontFamily.SansSerif, 800, 0.03f, 32)
    "nocturne", "graphite" -> DisplaySpec(FontFamily.SansSerif, 650, -0.01f)
    else -> DisplaySpec(FontFamily.SansSerif, 700, -0.01f)
}

/** Police mono d'un thème : celle du web quand Android a un équivalent (Cocon n'a pas de mono : la police du texte). */
fun lootyMono(theme: String): FontFamily = if (theme == "cocon") FontFamily.SansSerif else FontFamily.Monospace

/**
 * Typographie d'un thème : les titres (grand titre d'écran, titres de panneau et d'application) prennent le style « display »
 * du thème, le reste garde le style Material par défaut.
 */
fun lootyTypography(theme: String): Typography {
    val d = displaySpec(theme)
    val base = Typography()
    fun TextStyle.display(size: Int, weight: Int = d.weight) = copy(
        fontFamily = d.family, fontWeight = FontWeight(weight), fontSize = size.sp, lineHeight = (size * 1.2f).sp, letterSpacing = d.tracking.em,
    )
    return base.copy(
        displayLarge = base.displayLarge.display(d.size + 24), displayMedium = base.displayMedium.display(d.size + 16), displaySmall = base.displaySmall.display(d.size + 10),
        headlineLarge = base.headlineLarge.display(d.size + 6), headlineMedium = base.headlineMedium.display(d.size + 2), headlineSmall = base.headlineSmall.display(d.size),
        titleLarge = base.titleLarge.display(20, minOf(d.weight, 700)),
    )
}

/** Style des heures, compteurs et identifiants : police mono du thème, chiffres de largeur fixe. Prend la taille de [base]. */
@Composable
fun monoStyle(base: TextStyle = MaterialTheme.typography.labelMedium): TextStyle =
    base.copy(fontFamily = LocalMonoFamily.current, fontFeatureSettings = "tnum")

/** Material 3 Expressive : thème Looty résolu (thème, accent, clair/sombre), ou couleurs du téléphone (Android 12+) si la personne le choisit. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LootyTheme(content: @Composable () -> Unit) {
    val ctx = LocalContext.current
    AppTheme.load(ctx)
    val dark = when (AppTheme.effectiveMode()) { "light" -> false; "dark" -> true; else -> isSystemInDarkTheme() }
    val phone = AppTheme.phoneColors && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val look = AppTheme.look
    val accent = AppTheme.accent
    val scheme = if (phone) { if (dark) dynamicDarkColorScheme(ctx) else dynamicLightColorScheme(ctx) }
        else remember(look, accent, dark) { lootyColorScheme(Appearance.palette(look, accent, dark)) }
    val shapes = if (phone) Shapes() else remember(look) { lootyShapes(look) }
    // Icônes de la barre d'état et de navigation : lisibles sur le thème choisi (pas celui du téléphone).
    val view = androidx.compose.ui.platform.LocalView.current
    if (!view.isInEditMode) androidx.compose.runtime.SideEffect {
        (view.context as? android.app.Activity)?.window?.let { w ->
            androidx.core.view.WindowCompat.getInsetsController(w, view).apply { isAppearanceLightStatusBars = !dark; isAppearanceLightNavigationBars = !dark }
        }
    }
    val typography = if (phone) Typography() else remember(look) { lootyTypography(look) }
    val mono = if (phone) FontFamily.Monospace else lootyMono(look)
    CompositionLocalProvider(LocalMonoFamily provides mono) {
        MaterialExpressiveTheme(colorScheme = scheme, motionScheme = MotionScheme.expressive(), shapes = shapes, typography = typography, content = content)
    }
}
