package io.github.untypequicode.looty.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.api.*
import kotlinx.coroutines.launch

/** Les panneaux du tableau de bord quand le membre n'a rien changé (même ordre que sur le web). */
private val DEFAULT_PANELS = listOf(
    BoardPanel("deadlines", "deadlines", 0, 0), BoardPanel("courses", "courses", 5, 0),
    BoardPanel("messages", "messages", 0, 12), BoardPanel("notifications", "notifications", 6, 12),
)

/** Onglets de l'écran Moodle vers lesquels « Tout voir » mène. */
const val TAB_DEADLINES = 1
const val TAB_COURSES = 2
const val TAB_MESSAGES = 3
const val TAB_NOTIFICATIONS = 4

/**
 * Tableau de bord Moodle sur Android : les panneaux du membre empilés dans l'ordre de lecture
 * de la grille du web (de haut en bas, puis de gauche à droite). Il se règle depuis le web.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MoodleDashboard(state: AppState, open: (String?) -> Unit, goTo: (Int) -> Unit, onCourse: (Long, String) -> Unit, onConversation: (Long, String) -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var courses by remember { mutableStateOf<List<MoodleCourse>?>(null) }
    var deadlines by remember { mutableStateOf<List<MoodleDeadline>>(emptyList()) }
    var conversations by remember { mutableStateOf<List<MoodleConversation>>(emptyList()) }
    var notifs by remember { mutableStateOf<List<MoodleNotif>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    fun reload() {
        scope.launch {
            loading = true
            state.loadCoursePrefs()
            state.moodleDeadlines().onSuccess { deadlines = it }
            state.moodleConversations().onSuccess { conversations = it }
            state.moodleNotifications().onSuccess { notifs = it.notifications }
            state.moodleCourses().onSuccess { courses = it; error = null }.onFailure { error = errorText(ctx, it) }
            loading = false
        }
    }
    LaunchedEffect(Unit) { reload() }
    val list = courses
    val book = remember(list, state.coursePrefs) { CourseBook(list.orEmpty(), state.coursePrefs) }
    val panels = remember(state.boardPanels) { (state.boardPanels ?: DEFAULT_PANELS).sortedWith(compareBy({ it.y }, { it.x })) }
    val now = System.currentTimeMillis() / 1000
    val hiddenIds = remember(list) { list.orEmpty().filter { it.hidden }.map { it.id }.toSet() }

    PullToRefreshBox(isRefreshing = loading && list != null, onRefresh = { reload() }, modifier = Modifier.fillMaxSize()) {
        when {
            list == null && error != null -> EmptyState(Icons.Outlined.CloudOff, error!!)
            list == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { LoadingIndicatorCompat() }
            else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(16.dp, 4.dp, 16.dp, 96.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                items(panels, key = { it.i }) { p ->
                    val seeAll = when (p.kind) { "deadlines" -> TAB_DEADLINES; "courses" -> TAB_COURSES; "messages" -> TAB_MESSAGES; "notifications" -> TAB_NOTIFICATIONS; else -> null }
                    val title = p.title?.takeIf { it.isNotBlank() } ?: when (p.kind) {
                        "deadlines" -> stringResource(R.string.moodle_deadlines)
                        "courses" -> stringResource(R.string.moodle_courses)
                        "messages" -> stringResource(R.string.moodle_messages)
                        "notifications" -> stringResource(R.string.notifications)
                        "folder" -> p.folder?.let { book.pathOf(it) }.orEmpty()
                        "course" -> book.byId(p.course)?.let { book.nameOf(it) }.orEmpty()
                        else -> stringResource(R.string.crs_sort_progress)
                    }
                    val icon = when (p.kind) { "deadlines" -> Icons.Outlined.Assignment; "courses" -> Icons.Outlined.School; "messages" -> Icons.Outlined.Forum; "notifications" -> Icons.Outlined.Notifications; "folder" -> Icons.Outlined.Folder; "course" -> Icons.Outlined.School; else -> Icons.Outlined.Checklist }
                    val colors = MaterialTheme.colorScheme
                    LootySurface(Modifier.fillMaxWidth()) {
                        PanelHeader(icon, title, action = if (seeAll != null) stringResource(R.string.dash_see_all) else null, onAction = if (seeAll != null) { { goTo(seeAll) } } else null)
                        when (p.kind) {
                            "deadlines" -> {
                                val shown = deadlines.filter { p.opts?.includeHidden == true || it.course_id !in hiddenIds }.take(5)
                                if (shown.isEmpty()) PanelEmpty(stringResource(R.string.moodle_no_deadlines))
                                shown.forEach { d ->
                                    LootyRow(
                                        d.name.orEmpty(), onClick = { open(d.url) }, late = d.overdue,
                                        supporting = listOfNotNull(d.course, d.due?.let { mailFullDate(it) }).joinToString(" · ").ifEmpty { null },
                                        leading = { Icon(if (d.module == "quiz") Icons.Outlined.Quiz else Icons.Outlined.Assignment, null, Modifier.size(20.dp), tint = if (d.overdue) colors.error else colors.onSurfaceVariant) },
                                        trailing = d.action?.let { { Text(it, style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant) } },
                                    )
                                }
                            }
                            "courses", "folder" -> {
                                val scope2 = p.folder?.takeIf { p.kind == "folder" }?.let { book.treeOf(it).toSet() }
                                val filter = if (scope2 != null) "all" else p.opts?.filter ?: "progress"
                                val shown = book.courses.filter { matches(it, filter, now) && (scope2 == null || book.folderOf(it.id) in scope2) }
                                    .sortedByDescending { it.lastaccess ?: 0L }.take(6)
                                if (shown.isEmpty()) PanelEmpty(stringResource(R.string.moodle_no_courses))
                                shown.forEach { c -> CourseRow(c, book, onClick = { onCourse(c.id, book.nameOf(c)) }, onMenu = null, compact = true) }
                            }
                            "course" -> {
                                val c = book.byId(p.course)
                                if (c == null) PanelEmpty(stringResource(R.string.dash_pick_course)) else CourseRow(c, book, onClick = { onCourse(c.id, book.nameOf(c)) }, onMenu = null)
                            }
                            "progress" -> {
                                val shown = book.courses.filter { !it.hidden && it.progress != null }.sortedBy { it.progress }.take(6)
                                if (shown.isEmpty()) PanelEmpty(stringResource(R.string.moodle_no_courses))
                                shown.forEach { c ->
                                    Column {
                                        HorizontalDivider(color = colors.outlineVariant)
                                        Column(Modifier.fillMaxWidth().clickable { onCourse(c.id, book.nameOf(c)) }.padding(horizontal = 16.dp, vertical = 10.dp)) {
                                            Row(verticalAlignment = Alignment.CenterVertically) {
                                                Text(book.nameOf(c), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                                Text("${(c.progress ?: 0.0).toInt()} %", style = monoStyle(), color = colors.onSurfaceVariant)
                                            }
                                            Spacer(Modifier.height(8.dp))
                                            LinearProgressIndicator(
                                                progress = { ((c.progress ?: 0.0) / 100).toFloat().coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth().height(4.dp),
                                                color = colors.primary, trackColor = colors.surfaceVariant, gapSize = 0.dp, drawStopIndicator = {},
                                            )
                                        }
                                    }
                                }
                            }
                            "messages" -> {
                                val shown = conversations.take(3)
                                if (shown.isEmpty()) PanelEmpty(stringResource(R.string.moodle_no_messages))
                                shown.forEach { c ->
                                    LootyRow(
                                        buildAnnotatedString { withStyle(SpanStyle(fontWeight = if (c.unread > 0) FontWeight.SemiBold else FontWeight.Normal)) { append(c.name) } },
                                        onClick = { onConversation(c.id, c.name) }, supporting = c.last_text?.ifEmpty { null },
                                        meta = if (c.unread > 0) c.unread.toString() else null,
                                        leading = { Avatar(c.name, 28.dp) },
                                    )
                                }
                            }
                            "notifications" -> {
                                val shown = notifs.take(3)
                                if (shown.isEmpty()) PanelEmpty(stringResource(R.string.inbox_empty))
                                shown.forEach { n ->
                                    LootyRow(
                                        buildAnnotatedString { withStyle(SpanStyle(fontWeight = if (!n.read) FontWeight.SemiBold else FontWeight.Normal)) { append(n.subject.orEmpty()) } },
                                        onClick = if (n.url != null) { { open(n.url) } } else null,
                                        leading = { Icon(Icons.Outlined.Notifications, null, Modifier.size(20.dp), tint = if (n.read) colors.onSurfaceVariant else colors.primary) },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
