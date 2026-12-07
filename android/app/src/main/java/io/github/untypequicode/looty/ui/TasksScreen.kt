package io.github.untypequicode.looty.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.outlined.Circle
import androidx.compose.material.icons.outlined.TaskAlt
import androidx.compose.material.icons.outlined.ViewKanban
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.api.MyTask
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.launch

/**
 * Mes tâches, comme l'écran `phone` du mock-up : pastilles (à moi / tout, puis un filtre par tableau), groupes
 * En retard / Aujourd'hui / Cette semaine… avec leur compte en mono, lignes à filet fin.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TasksScreen(state: AppState, padding: PaddingValues, snackbar: SnackbarHostState) {
    val all = state.tasks.data.orEmpty()
    var board by rememberSaveable { mutableStateOf<String?>(null) }
    val boards = remember(all) { all.map { it.board_id to it.board_name }.distinct().sortedBy { it.second.lowercase() } }
    val list = if (board == null || boards.none { it.first == board }) all else all.filter { it.board_id == board }
    // Message « Tâche terminée · Annuler » rattaché à l'écran (la ligne disparaît de la liste).
    val screenScope = rememberCoroutineScope()
    val today = LocalDate.now()
    val groups = listOf(
        stringResource(R.string.overdue) to list.filter { localDate(it.due_date)?.isBefore(today) == true },
        stringResource(R.string.today) to list.filter { localDate(it.due_date) == today },
        stringResource(R.string.this_week) to list.filter { localDate(it.due_date)?.let { d -> d.isAfter(today) && !d.isAfter(today.plusDays(7)) } == true },
        stringResource(R.string.later) to list.filter { localDate(it.due_date)?.isAfter(today.plusDays(7)) == true },
        stringResource(R.string.no_date) to list.filter { it.due_date == null },
    ).filter { it.second.isNotEmpty() }
    Column(Modifier.padding(padding)) {
        LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(bottom = 4.dp)) {
            val scopes = listOf("mine" to R.string.tasks_mine, "all" to R.string.tasks_all)
            items(scopes, key = { it.first }) { (key, label) -> LootyChip(stringResource(label), selected = state.taskScope == key, onClick = { state.setScope(key) }) }
            if (boards.size > 1) {
                item(key = "sep") { VerticalDivider(Modifier.height(32.dp).padding(horizontal = 4.dp), color = MaterialTheme.colorScheme.outlineVariant) }
                items(boards, key = { "b" + it.first }) { (id, name) ->
                    LootyChip(name, selected = board == id, icon = Icons.Outlined.ViewKanban, onClick = { board = if (board == id) null else id })
                }
            }
        }
        PullToRefreshBox(isRefreshing = state.tasks.loading && state.tasks.data != null, onRefresh = { state.loadTasks() }) {
            if (state.tasks.data == null && state.tasks.loading) {
                SkeletonRows(6)
            } else if (list.isEmpty()) {
                LazyColumn(Modifier.fillMaxSize()) {
                    item { EmptyState(Icons.Outlined.TaskAlt, stringResource(R.string.no_tasks) + if (state.canEditBoards) "\n" + stringResource(R.string.tasks_new_hint) else "") }
                }
            } else {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 96.dp)) {
                    groups.forEach { (title, items) ->
                        item(key = "h$title") { SectionHeader(title, count = items.size) }
                        items(items, key = { it.id }) { t -> TaskRow(state, t, snackbar = snackbar, scope = screenScope, divider = t != items.first()) }
                    }
                }
            }
        }
    }
}

/** Échéance d'une tâche à droite de sa ligne : l'heure si c'est aujourd'hui (et qu'une heure est fixée), sinon le jour. */
@Composable
fun dueLabel(iso: String?): String? {
    val z = iso?.let { runCatching { Instant.parse(it).atZone(ZoneId.systemDefault()) }.getOrNull() } ?: return null
    val d = z.toLocalDate()
    return if (d == LocalDate.now() && (z.hour != 0 || z.minute != 0)) z.format(DateTimeFormatter.ofPattern("HH:mm")) else dayLabel(d)
}

/**
 * Ligne de tâche du mock-up : cercle à cocher (avec annulation), titre, tableau (· colonne) sous le titre avec l'icône du tableau,
 * échéance en mono à droite, en rouge et semi-gras si elle est dépassée. [divider] : filet au-dessus (faux pour la première d'un groupe).
 */
@Composable
fun TaskRow(state: AppState, t: MyTask, compact: Boolean = false, snackbar: SnackbarHostState? = null, scope: kotlinx.coroutines.CoroutineScope? = null, divider: Boolean = true) {
    val haptics = LocalHapticFeedback.current
    val opener = LocalOpener.current
    val colors = MaterialTheme.colorScheme
    var done by remember(t.id, t.done_by_me) { mutableStateOf(t.done_by_me) }
    val doneMsg = stringResource(R.string.task_done)
    val undo = stringResource(R.string.undo)
    val rowScope = rememberCoroutineScope()
    val canCheck = (t.assigned_to_me || !t.is_per_person) && state.canValidate
    val overdue = !done && localDate(t.due_date)?.isBefore(LocalDate.now()) == true
    val tint by animateColorAsState(if (done) colors.primary else colors.outline, label = "check")
    Column {
        if (divider) HorizontalDivider(color = colors.outlineVariant)
        Row(
            Modifier.fillMaxWidth().clickable { state.taskBoard[t.id] = t.board_id; opener.task(t.id) }.padding(start = 4.dp, end = 16.dp, top = 2.dp, bottom = 2.dp).heightIn(min = 56.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (canCheck) IconButton(onClick = {
                done = !done
                haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                state.toggleTask(t.id)
                if (done && snackbar != null) (scope ?: rowScope).launchUndo(snackbar, doneMsg, undo) { state.toggleTask(t.id) }
            }) { Icon(if (done) Icons.Filled.CheckCircle else Icons.Outlined.Circle, stringResource(R.string.task_done), Modifier.size(22.dp), tint = tint) }
            else Spacer(Modifier.width(48.dp))
            Spacer(Modifier.width(4.dp))
            Column(Modifier.weight(1f).padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    t.title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    color = if (done) colors.onSurfaceVariant else colors.onSurface, textDecoration = if (done) TextDecoration.LineThrough else null,
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Outlined.ViewKanban, null, Modifier.size(13.dp), tint = colors.onSurfaceVariant)
                    Spacer(Modifier.width(6.dp))
                    Text(
                        if (t.done_by_me && !compact) "${stringResource(R.string.done_by_me)} · ${t.board_name}" else if (compact) t.board_name else "${t.board_name} · ${t.column_name}",
                        style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            dueLabel(t.due_date)?.let {
                Spacer(Modifier.width(12.dp))
                Text(it, style = monoStyle(MaterialTheme.typography.labelMedium), color = if (overdue) colors.error else colors.onSurfaceVariant, fontWeight = if (overdue) FontWeight.SemiBold else null)
            }
        }
    }
}

private fun kotlinx.coroutines.CoroutineScope.launchUndo(snackbar: SnackbarHostState, msg: String, action: String, onUndo: () -> Unit) {
    launch {
        if (snackbar.showSnackbar(msg, actionLabel = action, duration = SnackbarDuration.Short) == SnackbarResult.ActionPerformed) onUndo()
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadingIndicatorCompat() = LoadingIndicator()
