package io.github.untypequicode.looty.ui

import android.content.Intent
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.outlined.Logout
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.BuildConfig
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.Session
import io.github.untypequicode.looty.SetupActivity
import kotlinx.coroutines.launch

@Composable
fun MoreScreen(state: AppState, padding: PaddingValues, onSignedOut: () -> Unit) {
    val ctx = LocalContext.current
    val s = state.session as? Session.Ready ?: return
    val ws = s.workspaceId
    val opener = LocalOpener.current
    var newBoard by remember { mutableStateOf(false) }
    val boardScope = rememberCoroutineScope()
    if (newBoard) NameDialog(stringResource(R.string.new_board), stringResource(R.string.board_name), "", onDismiss = { newBoard = false }) { name ->
        newBoard = false
        boardScope.launch { state.createBoard(name)?.let { opener.board(it) } }
    }
    val colors = MaterialTheme.colorScheme
    val availableUpdate = ctx.getSharedPreferences("looty", 0).getString("updateAvailable", null)
    val chevron: @Composable () -> Unit = { Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null, Modifier.size(20.dp), tint = colors.onSurfaceVariant) }
    fun icon(i: ImageVector): @Composable () -> Unit = { Icon(i, null, Modifier.size(20.dp), tint = colors.onSurfaceVariant) }
    // Comme sur le site : le mail n'est un écran du quotidien qu'avec une boîte connectée.
    val hasMail = !state.mailAccounts.data.isNullOrEmpty()
    @Composable
    fun MailRow() = LootyRow(stringResource(R.string.mail), onClick = { opener.route("mail") }, meta = state.mailUnread.takeIf { it > 0 }?.let { if (it > 99) "99+" else it.toString() }, leading = icon(Icons.Outlined.Mail), trailing = chevron)
    LazyColumn(Modifier.padding(padding).fillMaxSize(), contentPadding = PaddingValues(top = 4.dp, bottom = 96.dp)) {
        item {
            MorePanel {
                LootyRow(s.me.name, supporting = s.me.email, divider = false, onClick = { opener.route("settings/profile") }, leading = { Avatar(s.me.name, 44.dp) }, trailing = chevron)
            }
        }
        if (s.workspaces.size > 1) {
            item { SectionHeader(stringResource(R.string.workspace), count = s.workspaces.size) }
            item {
                MorePanel {
                    s.workspaces.forEachIndexed { i, w ->
                        LootyRow(w.name, divider = i > 0, onClick = { state.switchWorkspace(w.id) }, trailing = { RadioButton(selected = w.id == ws, onClick = null) })
                    }
                }
            }
        }
        // Les écrans du quotidien, puis « Outils » : mêmes groupes que la barre latérale du site.
        item { Spacer(Modifier.height(12.dp)) }
        item {
            MorePanel {
                LootyRow(stringResource(R.string.notifications), divider = false, onClick = { opener.route("notifications") }, leading = icon(Icons.Outlined.Notifications), trailing = chevron)
                LootyRow(stringResource(R.string.calendar), onClick = { opener.route("calendar") }, leading = icon(Icons.Outlined.CalendarMonth), trailing = chevron)
                if (hasMail) MailRow()
                LootyRow("Moodle", onClick = { opener.route("moodle") }, leading = icon(Icons.Outlined.School), trailing = chevron)
            }
        }
        item { SectionHeader(stringResource(R.string.tools)) }
        item {
            MorePanel {
                LootyRow(stringResource(R.string.announcements), divider = false, onClick = { opener.route("announcements") }, meta = state.unreadAnnouncements.takeIf { it > 0 }?.toString(), leading = icon(Icons.Outlined.Campaign), trailing = chevron)
                if (!hasMail) MailRow()
                if (state.wsRole != "guest") LootyRow(stringResource(R.string.study_title), onClick = { opener.route("study") }, leading = icon(Icons.Outlined.Checklist), trailing = chevron)
                LootyRow(stringResource(R.string.ai_title), onClick = { opener.route("ai") }, leading = icon(Icons.Outlined.AutoAwesome), trailing = chevron)
                LootyRow(stringResource(R.string.projects), onClick = { opener.route("projects") }, leading = icon(Icons.Outlined.Code), trailing = chevron)
                LootyRow(stringResource(R.string.drive), onClick = { opener.route("drive") }, leading = icon(Icons.Outlined.Cloud), trailing = chevron)
                LootyRow(stringResource(R.string.graph), onClick = { opener.route("graph") }, leading = icon(Icons.Outlined.Hub), trailing = chevron)
                LootyRow(stringResource(R.string.activity), onClick = { opener.route("activity") }, leading = icon(Icons.Outlined.History), trailing = chevron)
                LootyRow(stringResource(R.string.trash), onClick = { opener.route("trash") }, leading = icon(Icons.Outlined.Delete), trailing = chevron)
            }
        }
        item {
            SectionHeader(stringResource(R.string.boards), count = state.boards.size, action = if (state.canManageBoards) { {
                IconButton(onClick = { newBoard = true }) { Icon(Icons.Outlined.Add, stringResource(R.string.new_board), tint = colors.onSurfaceVariant) }
            } } else null)
        }
        if (state.boards.isNotEmpty()) item {
            MorePanel {
                state.boards.forEachIndexed { i, b ->
                    LootyRow(b.name, divider = i > 0, onClick = { opener.board(b.id) }, leading = icon(Icons.Outlined.ViewKanban), trailing = chevron)
                }
            }
        }
        // L'application elle-même : réglages, nouveautés (sur le site), mises à jour, instances, déconnexion.
        item { Spacer(Modifier.height(16.dp)) }
        item {
            MorePanel {
                LootyRow(stringResource(R.string.settings), divider = false, onClick = { opener.route("settings") }, leading = icon(Icons.Outlined.Settings), trailing = chevron)
                LootyRow(stringResource(R.string.whats_new), onClick = { openWeb(ctx, Paths.screen(ws, "whats-new")) }, leading = icon(Icons.Outlined.NewReleases))
                LootyRow(
                    stringResource(R.string.updates), onClick = { opener.route("updates") },
                    supporting = if (availableUpdate != null) stringResource(R.string.update_available_body, availableUpdate) else stringResource(R.string.update_installed, io.github.untypequicode.looty.update.Updater.current),
                    leading = icon(Icons.Outlined.SystemUpdate), trailing = chevron,
                )
                LootyRow(
                    stringResource(R.string.instances_title), onClick = { opener.route("instances") },
                    supporting = io.github.untypequicode.looty.Instances.active(ctx)?.origin?.substringAfter("://").orEmpty().ifEmpty { null },
                    leading = icon(Icons.Outlined.Dns), trailing = chevron,
                )
                LootyRow(stringResource(R.string.sign_out), onClick = { state.logout(onSignedOut) }, leading = { Icon(Icons.AutoMirrored.Outlined.Logout, null, Modifier.size(20.dp), tint = colors.error) })
            }
        }
        item { Text(stringResource(R.string.app_version, BuildConfig.VERSION_NAME), style = monoStyle(MaterialTheme.typography.labelSmall), color = colors.onSurfaceVariant, modifier = Modifier.padding(20.dp)) }
    }
}

/** Panneau de l'écran Plus : une [LootySurface] aux marges de l'écran. */
@Composable
private fun MorePanel(content: @Composable ColumnScope.() -> Unit) =
    LootySurface(Modifier.fillMaxWidth().padding(horizontal = 16.dp), content = content)
