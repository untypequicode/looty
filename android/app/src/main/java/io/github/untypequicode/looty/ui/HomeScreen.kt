package io.github.untypequicode.looty.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Article
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * Accueil, comme `pHome` du mock-up : date et salutation au style display, puis des cartes calmes
 * (Aujourd'hui, Mes tâches, Documents récents, Tableaux) faites de lignes à filet fin.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(state: AppState, padding: PaddingValues, onTasks: () -> Unit) {
    state.ws ?: return
    val colors = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    val first = state.me?.name?.split(" ")?.firstOrNull().orEmpty()
    val hour = LocalTime.now().hour
    val greeting = stringResource(if (hour < 12) R.string.greeting_morning else if (hour < 18) R.string.greeting_afternoon else R.string.greeting_evening, first)
    val today = LocalDate.now()
    val opener = LocalOpener.current
    val allTasks = state.tasks.data.orEmpty().filter { it.assigned_to_me && !it.done_by_me }
    // Tâches en retard : remontées dans la carte « Aujourd'hui », comme sur le web.
    val late = allTasks.filter { localDate(it.due_date)?.isBefore(today) == true }.take(3)
    val events = state.upcoming.data.orEmpty()
        .filter { Instant.parse(it.starts_at).atZone(ZoneId.systemDefault()).toLocalDate() == today }.take(5)
    val tasks = allTasks.take(6)
    val docs = state.pages.data.orEmpty().filter { it.last_viewed_at != null }.sortedByDescending { it.last_viewed_at }.take(4)
    // Annonces : épinglées puis récentes non expirées qui me sont adressées.
    val news = state.announcements.data?.announcements.orEmpty().filter { !it.expired && it.for_me }.take(3)
    val boards = state.overview.data?.boards.orEmpty()
    val seeAll = stringResource(R.string.view_all)
    PullToRefreshBox(isRefreshing = state.overview.loading && state.overview.data != null, onRefresh = { state.refreshAll() }, modifier = Modifier.padding(padding)) {
        LazyColumn(
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 96.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item {
                Column(Modifier.padding(start = 4.dp, top = 12.dp, bottom = 4.dp)) {
                    Text(
                        today.format(DateTimeFormatter.ofPattern("EEEE d MMMM", Locale.getDefault())).replaceFirstChar { it.uppercase() },
                        style = MaterialTheme.typography.labelLarge, color = colors.onSurfaceVariant,
                    )
                    Text(greeting, style = MaterialTheme.typography.displaySmall, color = colors.onSurface)
                }
            }
            if (news.isNotEmpty()) item {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    news.forEach { a -> Box(Modifier.clickable { opener.route("announcements") }) { AnnouncementCard(state, a, manage = false, compact = true) } }
                }
            }
            item {
                LootySurface {
                    PanelHeader(Icons.Outlined.WbSunny, stringResource(R.string.today), action = stringResource(R.string.calendar), onAction = { opener.route("calendar") })
                    if (events.isEmpty() && late.isEmpty()) {
                        HorizontalDivider(color = colors.outlineVariant)
                        EmptyState(Icons.Outlined.CalendarMonth, stringResource(R.string.no_events))
                    }
                    late.forEach { t ->
                        LootyRow(
                            t.title, onClick = { state.taskBoard[t.id] = t.board_id; opener.task(t.id) }, supporting = t.board_name,
                            meta = localDate(t.due_date)?.let { dayLabel(it) }, late = true,
                            leading = { Icon(Icons.Outlined.ErrorOutline, null, Modifier.size(24.dp), tint = colors.error) },
                        )
                    }
                    events.forEach { e ->
                        val start = Instant.parse(e.starts_at).atZone(ZoneId.systemDefault())
                        LootyRow(
                            e.summary, onClick = { opener.route("calendar") }, supporting = e.location,
                            meta = if (e.all_day) stringResource(R.string.all_day) else start.format(DateTimeFormatter.ofPattern("HH:mm")),
                            leading = { Icon(Icons.Outlined.CalendarMonth, null, Modifier.size(24.dp), tint = colors.onSurfaceVariant) },
                        )
                    }
                }
            }
            item {
                LootySurface {
                    PanelHeader(Icons.Outlined.TaskAlt, stringResource(R.string.my_tasks), action = seeAll, onAction = onTasks)
                    if (tasks.isEmpty() && !state.tasks.loading) {
                        HorizontalDivider(color = colors.outlineVariant)
                        EmptyState(Icons.Outlined.TaskAlt, stringResource(R.string.no_tasks))
                    }
                    tasks.forEach { t ->
                        val due = localDate(t.due_date)
                        LootyRow(
                            t.title, onClick = { state.taskBoard[t.id] = t.board_id; opener.task(t.id) }, supporting = "${t.board_name} · ${t.column_name}",
                            meta = due?.let { dayLabel(it) }, late = due?.isBefore(today) == true,
                            leading = {
                                if ((t.assigned_to_me || !t.is_per_person) && state.canValidate)
                                    IconButton(onClick = { state.toggleTask(t.id) }, Modifier.size(24.dp)) { Icon(Icons.Outlined.Circle, stringResource(R.string.task_done), tint = colors.outline) }
                                else Icon(Icons.Outlined.Circle, null, Modifier.size(24.dp), tint = colors.outline)
                            },
                        )
                    }
                }
            }
            if (docs.isNotEmpty()) item {
                LootySurface {
                    PanelHeader(Icons.AutoMirrored.Outlined.Article, stringResource(R.string.recent_docs), action = seeAll, onAction = { opener.route("docs") })
                    docs.forEach { p ->
                        LootyRow(
                            p.title.ifBlank { stringResource(R.string.untitled) }, onClick = { opener.route("doc/${p.id}") },
                            meta = p.last_viewed_at?.let { relativeTime(it, ctx) },
                            leading = { Icon(Icons.AutoMirrored.Outlined.Article, null, Modifier.size(24.dp), tint = colors.onSurfaceVariant) },
                        )
                    }
                }
            }
            if (boards.isNotEmpty()) item {
                LootySurface {
                    PanelHeader(Icons.Outlined.ViewKanban, stringResource(R.string.boards))
                    boards.forEach { b ->
                        LootyRow(
                            b.name, onClick = { opener.board(b.id) }, meta = "${b.total - b.done}", late = b.overdue > 0,
                            supporting = if (b.overdue > 0) "${b.overdue} ${stringResource(R.string.stat_overdue).lowercase()}" else null,
                            trailing = { LinearProgressIndicator(progress = { if (b.total == 0) 0f else b.done.toFloat() / b.total }, Modifier.width(48.dp)) },
                        )
                    }
                }
            }
        }
    }
}
