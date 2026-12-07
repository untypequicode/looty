package io.github.untypequicode.looty.ui

import android.content.Context
import android.content.res.Configuration
import android.os.Build

/**
 * Apparence résolue hors de Compose : widgets, notifications et écrans en vues (WebView) lisent ici
 * les mêmes couleurs que l'application (thème, accent, clair/sombre choisis), sans couleur littérale.
 */
object ResolvedColors {
    /** Mode sombre effectif : le choix de l'appareil, sinon le défaut de l'instance, sinon le système. */
    fun dark(ctx: Context): Boolean {
        AppTheme.load(ctx)
        return when (AppTheme.effectiveMode()) {
            "light" -> false
            "dark" -> true
            else -> (ctx.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        }
    }

    /** Couleurs du téléphone (Material You) choisies et disponibles. */
    fun phone(ctx: Context): Boolean {
        AppTheme.load(ctx)
        return AppTheme.phoneColors && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    }

    /** Palette du thème résolu, dans le mode donné (par défaut le mode effectif). */
    fun palette(ctx: Context, dark: Boolean = dark(ctx)): Palette {
        AppTheme.load(ctx)
        return Appearance.palette(AppTheme.look, AppTheme.accent, dark)
    }
}
