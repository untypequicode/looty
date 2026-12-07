package io.github.untypequicode.looty.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Article
import androidx.compose.material.icons.automirrored.outlined.Article
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import io.github.untypequicode.looty.R

/** Ouverture des écrans natifs de détail depuis n'importe quel écran. */
class Opener(val task: (String) -> Unit, val board: (String) -> Unit, val route: (String) -> Unit = {})

val LocalOpener = staticCompositionLocalOf { Opener({}, {}) }

/** Onglet de la barre du bas : [route] de navigation, libellé, icône au repos et icône choisie. */
class Tab(val route: String, val label: Int, val icon: ImageVector, val selected: ImageVector)

/** Les cinq onglets, dans l'ordre de la barre du bas. */
val TABS = listOf(
    Tab("home", R.string.nav_home, Icons.Outlined.Home, Icons.Filled.Home),
    Tab("tasks", R.string.nav_tasks, Icons.Outlined.TaskAlt, Icons.Filled.TaskAlt),
    Tab("docs", R.string.nav_docs, Icons.AutoMirrored.Outlined.Article, Icons.AutoMirrored.Filled.Article),
    Tab("inbox", R.string.nav_inbox, Icons.Outlined.Inbox, Icons.Filled.Inbox),
    Tab("more", R.string.nav_more, Icons.Outlined.Menu, Icons.Filled.Menu),
)

/**
 * Barre de navigation du bas, comme le mock-up : fond de l'écran, filet fin au-dessus, libellé de 11 sp (semi-gras sur l'onglet actif)
 * et pastille de la couleur du thème derrière l'icône active. [unread] affiche le badge de l'onglet « inbox ».
 */
@Composable
fun LootyBottomBar(route: String, unread: Int, onSelect: (Tab) -> Unit) {
    val colors = MaterialTheme.colorScheme
    Column {
        HorizontalDivider(color = colors.outlineVariant)
        NavigationBar(containerColor = colors.background, contentColor = colors.onSurface, tonalElevation = androidx.compose.ui.unit.Dp.Hairline) {
            TABS.forEach { tab ->
                val selected = route == tab.route
                NavigationBarItem(
                    selected = selected,
                    onClick = { onSelect(tab) },
                    icon = {
                        BadgedBox(badge = { if (tab.route == "inbox" && unread > 0) Badge { androidx.compose.material3.Text(if (unread > 99) "99+" else unread.toString()) } }) {
                            Icon(if (selected) tab.selected else tab.icon, null)
                        }
                    },
                    label = {
                        androidx.compose.material3.Text(
                            stringResource(tab.label), style = MaterialTheme.typography.labelSmall,
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                        )
                    },
                    colors = NavigationBarItemDefaults.colors(
                        selectedIconColor = colors.onPrimaryContainer, selectedTextColor = colors.onSurface, indicatorColor = colors.primaryContainer,
                        unselectedIconColor = colors.onSurfaceVariant, unselectedTextColor = colors.onSurfaceVariant,
                    ),
                )
            }
        }
    }
}
