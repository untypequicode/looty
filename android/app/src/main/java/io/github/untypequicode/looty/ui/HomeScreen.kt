package io.github.untypequicode.looty.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.api.FeedItem
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/**
 * Accueil, comme `pHome` du mock-up : grand bonjour au style display et la date en dessous, puis des panneaux calmes
 * à lignes fines : Aujourd'hui (événements et tâches en retard), Mes tâches, Documents récents, Activité, Tableaux.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(state: AppState, padding: PaddingValues, onTasks: () -> Unit) {
    val ctx = LocalContext.current
    state.ws ?: return
    val first = state.me?.name?.split(" ")?.firstOrNull().orEmpty()
    val hour = LocalTime.now().hour
    val greeting = stringResource(if (hour < 12) R.string.greeting_morning else if (hour < 18) R.string.greeting_afternoon else R.string.greeting_evening, first)
    val date = LocalDate.now().format(DateTimeFormatter.ofLocalizedDate(FormatStyle.FULL)).replaceFirstChar { it.uppercase() }
    val opener = LocalOpener.current
    val today = LocalDate.now()
    val allTasks = state.tasks.data.orEmpty()
    val firstLoad = state.tasks.data == null && state.tasks.loading
    PullToRefreshBox(isRefreshing = state.overview.loading && state.overview.data != null, onRefresh = { state.refreshAll() }, modifier = Modifier.padding(padding)) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 96.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            item(key = "greet") { PageHeading(greeting, meta = date) }

            // Annonces : épinglées puis récentes non expirées qui me sont adressées.
            val news = state.announcements.data?.announcements.orEmpty().filter { !it.expired && it.for_me }.take(3)
            if (news.isNotEmpty()) item(key = "news") {
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    PanelHeader(Icons.Outlined.Campaign, stringResource(R.string.announcements), action = stringResource(R.string.view_all), onAction = { opener.route("announcements") })
                    news.forEach { a -> Box(Modifier.clickable { opener.route("announcements") }) { AnnouncementCard(state, a, manage = false, compact = true) } }
                }
            }

            // Aujourd'hui : prochains événements puis tâches en retard.
            item(key = "today") {
                val events = state.upcoming.data.orEmpty().take(4)
                val late = allTasks.filter { it.assigned_to_me && !it.done_by_me && localDate(it.due_date)?.isBefore(today) == true }.take(3)
                HomePanel {
                    PanelHeader(Icons.Outlined.WbSunny, stringResource(R.string.today), action = stringResource(R.string.calendar), onAction = { opener.route("calendar") })
                    if (events.isEmpty() && late.isEmpty()) PanelEmpty(stringResource(R.string.home_nothing_today))
                    events.forEach { e ->
                        val start = runCatching { Instant.parse(e.starts_at).atZone(ZoneId.systemDefault()) }.getOrNull()
                        val day = start?.toLocalDate()
                        LootyRow(
                            e.summary, onClick = { opener.route("calendar") },
                            supporting = listOfNotNull(
                                day?.takeIf { it != today }?.let { dayLabel(it) }, if (e.all_day) stringResource(R.string.all_day) else null, e.location?.takeIf { it.isNotBlank() },
                            ).joinToString(" · ").ifEmpty { null },
                            leading = { TimeSlot(if (e.all_day) "" else hhmm(e.starts_at)) },
                        )
                    }
                    late.forEach { t ->
                        LootyRow(
                            t.title, onClick = { state.taskBoard[t.id] = t.board_id; opener.task(t.id) },
                            supporting = stringResource(R.string.home_late_since, localDate(t.due_date)?.let { dayLabel(it) } ?: ""), late = true,
                            leading = { Box(Modifier.width(44.dp)) { Icon(Icons.Outlined.ErrorOutline, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.error) } },
                        )
                    }
                }
            }

            // Mes tâches : les prochaines tâches à faire par moi.
            item(key = "tasks") {
                val tasks = allTasks.filter { it.assigned_to_me && !it.done_by_me }.take(5)
                HomePanel {
                    PanelHeader(Icons.Outlined.TaskAlt, stringResource(R.string.my_tasks), action = stringResource(R.string.view_all), onAction = onTasks)
                    when {
                        firstLoad -> SkeletonRows(3)
                        tasks.isEmpty() -> PanelEmpty(stringResource(R.string.no_tasks))
                        else -> tasks.forEach { t -> TaskRow(state, t, compact = true) }
                    }
                }
            }

            // Documents récents : derniers ouverts, sinon derniers modifiés.
            item(key = "docs") {
                val pages = state.pages.data.orEmpty()
                val viewed = pages.filter { it.last_viewed_at != null }.sortedByDescending { it.last_viewed_at }
                val recent = (viewed.ifEmpty { pages.filter { it.updated_at != null }.sortedByDescending { it.updated_at } }).take(4)
                HomePanel {
                    PanelHeader(Icons.Outlined.Description, stringResource(R.string.home_recent_docs))
                    if (recent.isEmpty()) PanelEmpty(stringResource(R.string.home_no_docs))
                    recent.forEach { p ->
                        LootyRow(
                            p.title.ifBlank { stringResource(R.string.untitled) }, onClick = { opener.route("doc/${p.id}") },
                            meta = (p.last_viewed_at ?: p.updated_at)?.let { relativeTime(it, ctx) },
                            leading = { DocIcon(p) },
                        )
                    }
                }
            }

            // Activité : dernières actions sur les tableaux de l'espace.
            item(key = "activity") {
                val acts = state.overview.data?.activity.orEmpty().take(5)
                HomePanel {
                    PanelHeader(Icons.Outlined.History, stringResource(R.string.activity), action = stringResource(R.string.view_all), onAction = { opener.route("activity") })
                    if (acts.isEmpty()) PanelEmpty(stringResource(R.string.home_no_activity))
                    acts.forEach { a ->
                        val name = state.members[a.user_id]?.name ?: a.user_name ?: "?"
                        val verb = feedVerb(FeedItem(id = a.id, source = "task", type = a.activity_type, created_at = a.created_at, user_id = a.user_id,
                            user_name = a.user_name, target_id = a.task_id, title = a.task_title, board_id = a.board_id, board_name = a.board_name, new_value = a.new_value))
                        LootyRow(
                            buildAnnotatedString { withStyle(SpanStyle(fontWeight = FontWeight.SemiBold)) { append(name) }; append(" $verb ${a.task_title}") },
                            onClick = { state.taskBoard[a.task_id] = a.board_id; opener.task(a.task_id) },
                            meta = relativeTime(a.created_at, ctx),
                            leading = { Avatar(name, 24.dp) },
                        )
                    }
                }
            }

            // Tableaux : avancement en barre discrète, tâches ouvertes et en retard en mono.
            val boards = state.overview.data?.boards.orEmpty()
            if (boards.isNotEmpty()) item(key = "boards") {
                HomePanel {
                    PanelHeader(Icons.Outlined.ViewKanban, stringResource(R.string.boards))
                    boards.forEach { b ->
                        Column(Modifier.clickable { opener.board(b.id) }) {
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(b.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, modifier = Modifier.weight(1f))
                                    Text((b.total - b.done).toString(), style = monoStyle(), color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    if (b.overdue > 0) Text(" · ${b.overdue}", style = monoStyle(), color = MaterialTheme.colorScheme.error, fontWeight = FontWeight.SemiBold)
                                }
                                Spacer(Modifier.height(8.dp))
                                LinearProgressIndicator(
                                    progress = { if (b.total == 0) 0f else b.done.toFloat() / b.total }, modifier = Modifier.fillMaxWidth().height(4.dp),
                                    color = MaterialTheme.colorScheme.primary, trackColor = MaterialTheme.colorScheme.surfaceVariant, gapSize = 0.dp, drawStopIndicator = {},
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Panneau de l'accueil : une [LootySurface] aux marges de l'écran. */
@Composable
private fun HomePanel(content: @Composable ColumnScope.() -> Unit) =
    LootySurface(Modifier.fillMaxWidth().padding(horizontal = 16.dp), content = content)

/** Heure d'un événement dans la colonne de gauche d'une ligne (mono, largeur fixe pour aligner les titres). */
@Composable
fun TimeSlot(text: String) {
    Text(text, style = monoStyle(MaterialTheme.typography.labelLarge), color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, modifier = Modifier.width(44.dp))
}
