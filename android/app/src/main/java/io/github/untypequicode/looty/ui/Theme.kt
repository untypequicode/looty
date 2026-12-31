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
    /** Choix de la personne pour tous ses espaces. */
    var account by mutableStateOf(Level()); private set
    /** Résultat rendu par le serveur pour l'espace ouvert (null : serveur plus ancien, ou choix changé depuis). */
    private var served: Level? = null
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
    fun setWorkspace(ctx: Context, id: String, theme: String?, accent: String?, resolved: Level?) {
        load(ctx)
        served = resolved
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
        if (id == wsId) {
            val next = Level(theme, accent)
            if (next != member) served = null
            member = next
            recompute(ctx)
        }
    }

    /** Choix de la personne pour tous ses espaces (`look` et `accent` de GET /api/auth/me). */
    fun setAccount(ctx: Context, theme: String?, accent: String?) {
        load(ctx)
        val next = Level(theme, accent)
        if (next != account) served = null
        account = next
        recompute(ctx)
    }

    private fun recompute(ctx: Context) {
        val r = served?.let { Appearance.resolve(it, null, null, null) } ?: Appearance.resolve(member, account, workspace, instance)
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

/**
 * Couleurs d'état du thème (`--green`, `--yellow`, `--orange`, `--blue` du web ; le rouge est `colorScheme.error`) :
 * priorités, favoris, encadrés, liens du graphe. Lues par [stateColors] ; jamais de couleur littérale dans un écran.
 */
data class StateColors(val green: Color, val yellow: Color, val orange: Color, val blue: Color)

private fun sc(green: Long, yellow: Long, orange: Long, blue: Long) = StateColors(Color(green), Color(yellow), Color(orange), Color(blue))

/** Couleurs d'état d'un thème, relevées dans les fichiers de thème du web (`frontend/app/assets/css/themes/, un fichier par thème`, `tokens.css`). */
fun lootyStates(theme: String, dark: Boolean): StateColors = when (theme) {
    "sumi" -> if (dark) sc(0xFF8CC487, 0xFFE3B04B, 0xFFE9B66A, 0xFFA9BCE4) else sc(0xFF4A7446, 0xFF8A5F0B, 0xFFA8570F, 0xFF2C3E63)
    "grille" -> if (dark) sc(0xFF5FBF8A, 0xFFE6C14A, 0xFFFF9A4D, 0xFF6AAAF0) else sc(0xFF1F8F58, 0xFFB88A00, 0xFFC4560A, 0xFF2563C4)
    "metro" -> if (dark) sc(0xFF2EB872, 0xFFF5C542, 0xFFF5A524, 0xFF5B8CF0) else sc(0xFF1C8A52, 0xFFA87400, 0xFFB25C00, 0xFF2563D6)
    "cocon" -> if (dark) sc(0xFF3DD47A, 0xFFF2C94C, 0xFFF2994A, 0xFF4EA7FC) else sc(0xFF0F7F45, 0xFFD9A400, 0xFFE5782A, 0xFF2F84E4)
    "riso" -> if (dark) sc(0xFF3FD2C0, 0xFFFFE24A, 0xFFFFA176, 0xFF93B0FF) else sc(0xFF0E8A7E, 0xFF8F6B00, 0xFFA8440C, 0xFF2B4C9B)
    "surligneur" -> if (dark) sc(0xFF7FE2A3, 0xFFF1E35C, 0xFFFFB066, 0xFF7CC4FF) else sc(0xFF1C7A43, 0xFF8F6B00, 0xFFA8520C, 0xFF1F5FA8)
    "departs" -> if (dark) sc(0xFF43D17F, 0xFFF2C94C, 0xFFFFB21E, 0xFF4EA7FC) else sc(0xFF16824A, 0xFFD9A400, 0xFFA35610, 0xFF2F84E4)
    "tampon" -> if (dark) sc(0xFF9DB6FF, 0xFFE3B04B, 0xFFFFA673, 0xFF9DB6FF) else sc(0xFF1F3E9C, 0xFF8A5F0B, 0xFFB4480D, 0xFF1F3E9C)
    // Nocturne, Graphite et couleurs du téléphone : les valeurs de base du web.
    else -> if (dark) sc(0xFF4CB782, 0xFFF2C94C, 0xFFF2994A, 0xFF4EA7FC) else sc(0xFF26A46B, 0xFFD9A400, 0xFFE5782A, 0xFF2F84E4)
}

val LocalStateColors = staticCompositionLocalOf { lootyStates("nocturne", true) }

/** Couleurs d'état du thème courant. */
val stateColors: StateColors @Composable get() = LocalStateColors.current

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
    val states = remember(look, dark, phone) { lootyStates(if (phone) "nocturne" else look, dark) }
    CompositionLocalProvider(LocalMonoFamily provides mono, LocalStateColors provides states) {
        MaterialExpressiveTheme(colorScheme = scheme, motionScheme = MotionScheme.expressive(), shapes = shapes, typography = typography, content = content)
    }
}
