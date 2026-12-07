package io.github.untypequicode.looty.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.Session
import io.github.untypequicode.looty.api.*
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

private fun kindLabel(kind: String): Int = when (kind) {
    StudyKind.QCM -> R.string.study_kind_qcm
    StudyKind.QUESTIONNAIRE -> R.string.study_kind_questionnaire
    StudyKind.FLASHCARDS -> R.string.study_kind_flashcards
    else -> R.string.study_kind_summary
}

private fun kindIcon(kind: String) = when (kind) {
    StudyKind.QCM -> Icons.Outlined.Checklist
    StudyKind.QUESTIONNAIRE -> Icons.Outlined.QuestionAnswer
    StudyKind.FLASHCARDS -> Icons.Outlined.Style
    else -> Icons.Outlined.Description
}
/** Mes entraînements (espace courant en premier, puis les autres espaces dont l'espace personnel). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StudyListScreen(state: AppState, onBack: () -> Unit, onOpen: (String) -> Unit) {
    val s = state.session as? Session.Ready
    LaunchedEffect(Unit) { state.loadStudySets() }
    val names = s?.workspaces.orEmpty().associate { it.id to it.name }
    val sets = state.studySets.data
    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        topBar = { LootyTopBar(stringResource(R.string.study_title), onBack = onBack) },
    ) { padding ->
        PullToRefreshBox(isRefreshing = state.studySets.loading && sets != null, onRefresh = { state.loadStudySets() }, modifier = Modifier.padding(padding).fillMaxSize()) {
            when {
                sets == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    if (state.studySets.error != null) Text(stringResource(R.string.error_generic), color = MaterialTheme.colorScheme.onSurfaceVariant) else LoadingIndicatorCompat()
                }
                sets.isEmpty() -> EmptyState(Icons.Outlined.Checklist, stringResource(R.string.study_empty))
                else -> {
                    val groups = sets.groupBy { it.workspace_id }.entries.sortedBy { if (it.key == s?.workspaceId) 0 else 1 }
                    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 96.dp)) {
                        groups.forEach { (ws, list) ->
                            item(key = "g$ws") {
                                Column {
                                    if (groups.size > 1) SectionHeader(names[ws].orEmpty(), count = list.size)
                                    else Spacer(Modifier.height(8.dp))
                                    LootySurface(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                                        list.forEachIndexed { i, set ->
                                            LootyRow(
                                                set.title.ifBlank { stringResource(R.string.untitled) }, divider = i > 0, onClick = { onOpen(set.id) },
                                                supporting = stringResource(kindLabel(set.kind)) + " · " + pluralStringResource(R.plurals.study_items, set.item_count, set.item_count),
                                                meta = if (set.last_score != null && set.last_max != null) stringResource(R.string.study_last_score, set.last_score, set.last_max) else null,
                                                leading = { Icon(kindIcon(set.kind), null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant) },
                                                trailing = if (set.private_to != null) { { Icon(Icons.Outlined.Lock, stringResource(R.string.study_personal), Modifier.size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant) } } else null,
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
    }
}

/** Un entraînement : réviser (selon son type), historique des tentatives, liens. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StudyScreen(state: AppState, id: String, onBack: () -> Unit) {
    var set by remember(id) { mutableStateOf<StudySet?>(null) }
    var loaded by remember(id) { mutableStateOf(false) }
    var tab by remember(id) { mutableIntStateOf(0) }
    var links by remember(id) { mutableStateOf<List<StudyLink>>(emptyList()) }
    LaunchedEffect(id) {
        set = state.studySet(id); loaded = true
        links = state.studyLinks(id)
    }
    val cur = set
    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        topBar = { LootyTopBar(cur?.title?.ifBlank { null } ?: stringResource(R.string.study_title), onBack = onBack) },
    ) { padding ->
        Column(Modifier.padding(padding).fillMaxSize()) {
            if (cur == null) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    if (!loaded) LoadingIndicatorCompat() else Text(stringResource(R.string.study_not_found), Modifier.padding(24.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            } else {
                val scored = !StudyKind.isCards(cur.kind)
                if (scored) Row(Modifier.padding(horizontal = 16.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    LootyChip(stringResource(R.string.study_tab_practice), selected = tab == 0, onClick = { tab = 0 })
                    LootyChip(stringResource(R.string.study_tab_history), selected = tab == 1, onClick = { tab = 1 })
                }
                Text(stringResource(R.string.study_privacy_note), Modifier.padding(horizontal = 20.dp, vertical = 6.dp), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Box(Modifier.weight(1f)) {
                    when {
                        cur.items.isEmpty() -> Text(stringResource(R.string.study_no_items), Modifier.padding(24.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
                        scored && tab == 1 -> StudyHistory(state, cur, links)
                        cur.kind == StudyKind.SUMMARY -> StudySummaryView(state, cur, links)
                        cur.kind == StudyKind.FLASHCARDS -> StudyFlashcards(state, cur, links)
                        else -> StudyPlayer(state, cur, links)
                    }
                }
            }
        }
    }
}

/** Liens de l'entraînement vers les éléments de l'espace : un appui ouvre l'élément quand l'application sait l'afficher. */
@Composable
private fun LinksSection(links: List<StudyLink>) {
    if (links.isEmpty()) return
    val opener = LocalOpener.current
    Column {
        SectionHeader(stringResource(R.string.study_links), count = links.size)
        LootySurface(Modifier.fillMaxWidth()) {
            links.forEachIndexed { i, l ->
                val icon = when (l.target_kind) { "page" -> Icons.Outlined.Description; "task" -> Icons.Outlined.TaskAlt; "board" -> Icons.Outlined.ViewKanban; "event" -> Icons.Outlined.Event; else -> Icons.Outlined.Code }
                LootyRow(
                    l.title, divider = i > 0, leading = { Icon(icon, null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant) },
                    onClick = {
                        when (l.target_kind) { "page" -> opener.route("doc/${l.target_id}"); "task" -> opener.task(l.target_id); "board" -> opener.board(l.target_id); "project" -> opener.route("project/${l.target_id}"); "event" -> opener.route("calendar") }
                    },
                )
            }
        }
    }
}

/** Barre de progression discrète (4 dp, piste calme), comme celle des tableaux de l'accueil. */
@Composable
private fun QuietBar(progress: Float, modifier: Modifier = Modifier) =
    LinearProgressIndicator(
        progress = { progress }, modifier = modifier.fillMaxWidth().height(4.dp),
        color = MaterialTheme.colorScheme.primary, trackColor = MaterialTheme.colorScheme.surfaceVariant, gapSize = 0.dp, drawStopIndicator = {},
    )

/** QCM et questionnaires : réponses, correction (serveur, ou locale hors ligne), score. */
@Composable
private fun StudyPlayer(state: AppState, set: StudySet, links: List<StudyLink>) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val answers = remember(set.id) { mutableStateMapOf<String, JsonElement>() }
    var result by remember(set.id) { mutableStateOf<AttemptResult?>(null) }
    var started by remember(set.id) { mutableStateOf(java.time.Instant.now().toString()) }
    var busy by remember(set.id) { mutableStateOf(false) }
    var error by remember(set.id) { mutableStateOf<String?>(null) }
    val res = result
    val colors = MaterialTheme.colorScheme
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 96.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (res != null) item(key = "score") {
            LootySurface(Modifier.fillMaxWidth()) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (res.attempt.max_score > 0) {
                        Text(stringResource(R.string.study_score, res.attempt.score, res.attempt.max_score), style = monoStyle(MaterialTheme.typography.headlineSmall))
                        QuietBar(res.attempt.score.toFloat() / res.attempt.max_score)
                    } else Text(stringResource(R.string.study_saved_offline), style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
                }
            }
        }
        itemsIndexed(set.items, key = { _, q -> q.id }) { i, q ->
            val fix = res?.correction?.firstOrNull { c -> c.item_id == q.id }
            val locked = res != null
            LootySurface(Modifier.fillMaxWidth()) {
                Column(Modifier.padding(horizontal = 16.dp, vertical = 14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row { Text("${i + 1}.  ", style = monoStyle(MaterialTheme.typography.titleSmall), color = colors.onSurfaceVariant); ChatMarkdown(q.prompt) }
                    when (q.type) {
                        "single" -> q.choices.orEmpty().forEach { c ->
                            val on = (answers[q.id] as? JsonPrimitive)?.contentOrNull == c.id
                            Row(Modifier.fillMaxWidth().clickable(enabled = !locked) { answers[q.id] = JsonPrimitive(c.id) }, verticalAlignment = Alignment.CenterVertically) {
                                RadioButton(selected = on, onClick = null, enabled = !locked); Spacer(Modifier.width(8.dp)); ChatMarkdown(c.text)
                            }
                        }
                        "multi" -> q.choices.orEmpty().forEach { c ->
                            val cur = (answers[q.id] as? JsonArray).orEmpty().mapNotNull { x -> (x as? JsonPrimitive)?.contentOrNull }
                            val on = c.id in cur
                            Row(Modifier.fillMaxWidth().clickable(enabled = !locked) { answers[q.id] = JsonArray((if (on) cur - c.id else cur + c.id).map { x -> JsonPrimitive(x) }) }, verticalAlignment = Alignment.CenterVertically) {
                                Checkbox(checked = on, onCheckedChange = null, enabled = !locked); Spacer(Modifier.width(8.dp)); ChatMarkdown(c.text)
                            }
                        }
                        else -> OutlinedTextField(
                            value = (answers[q.id] as? JsonPrimitive)?.contentOrNull.orEmpty(), onValueChange = { v -> answers[q.id] = JsonPrimitive(v) },
                            enabled = !locked, label = { Text(stringResource(R.string.study_your_answer)) }, modifier = Modifier.fillMaxWidth(), singleLine = true,
                        )
                    }
                    if (fix != null) {
                        val expected = StudyLogic.expectedText(q, fix.answer)
                        HorizontalDivider(color = colors.outlineVariant)
                        when (fix.correct) {
                            true -> Text("✓ " + stringResource(R.string.study_right), color = stateColors.green, style = MaterialTheme.typography.labelLarge)
                            false -> Text("✗ " + stringResource(R.string.study_wrong), color = colors.error, style = MaterialTheme.typography.labelLarge)
                            null -> Text(stringResource(R.string.study_unscored), color = colors.onSurfaceVariant, style = MaterialTheme.typography.labelLarge)
                        }
                        if (fix.correct != true && expected.isNotBlank()) { Text(stringResource(R.string.study_expected) + " :", style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant); ChatMarkdown(expected) }
                        if (fix.explanation.isNotBlank()) ChatMarkdown(fix.explanation)
                    }
                }
            }
        }
        item(key = "action") {
            error?.let { Text(it, color = colors.error, modifier = Modifier.padding(bottom = 8.dp)) }
            if (res == null) Button(enabled = !busy, onClick = {
                busy = true; error = null
                scope.launch {
                    state.submitStudyAttempt(set, answers.toMap(), started).onSuccess { result = it }.onFailure { e -> if (e is kotlinx.coroutines.CancellationException) throw e; error = errorText(ctx, e) }
                    busy = false
                }
            }) { Text(stringResource(R.string.study_submit)) }
            else OutlinedButton(onClick = { answers.clear(); result = null; started = java.time.Instant.now().toString() }) { Text(stringResource(R.string.study_restart)) }
        }
        item(key = "links") { LinksSection(links) }
    }
}

/** Historique des tentatives et statistiques (privé à la personne). */
@Composable
private fun StudyHistory(state: AppState, set: StudySet, links: List<StudyLink>) {
    val ctx = LocalContext.current
    var attempts by remember(set.id) { mutableStateOf<List<StudyAttempt>?>(null) }
    LaunchedEffect(set.id) { attempts = state.studyAttempts(set.id) }
    val list = attempts
    if (list == null) { Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { LoadingIndicatorCompat() }; return }
    val st = StudyLogic.stats(list)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 96.dp)) {
        item {
            LootySurface(Modifier.fillMaxWidth()) {
                Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
                    Stat(st.count.toString(), stringResource(R.string.study_attempts))
                    Stat("${st.average}%", stringResource(R.string.study_average))
                    Stat("${st.best}%", stringResource(R.string.study_best))
                }
            }
        }
        item {
            Column(Modifier.padding(top = 8.dp)) {
                SectionHeader(stringResource(R.string.study_attempts), count = list.size)
                LootySurface(Modifier.fillMaxWidth()) {
                    if (list.isEmpty()) Text(stringResource(R.string.study_no_attempts), Modifier.padding(16.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    list.forEachIndexed { i, a ->
                        LootyRow(
                            relativeTime(a.started_at, ctx), divider = i > 0,
                            supporting = if (a.pending) stringResource(R.string.study_pending) else null,
                            meta = if (a.max_score > 0) "${a.score}/${a.max_score}" else null,
                            trailing = if (a.max_score <= 0 && a.pending) { { Icon(Icons.Outlined.Sync, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant) } } else null,
                        )
                    }
                }
            }
        }
        item { LinksSection(links) }
    }
}

@Composable
private fun Stat(value: String, label: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(value, style = monoStyle(MaterialTheme.typography.headlineSmall))
        Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** Fiches : recto/verso puis évaluation. L'évaluation est gardée sur l'appareil et envoyée dès que le réseau est là. */
@Composable
private fun StudyFlashcards(state: AppState, set: StudySet, links: List<StudyLink>) {
    val scope = rememberCoroutineScope()
    var cards by remember(set.id) { mutableStateOf<List<CardState>?>(null) }
    var all by remember(set.id) { mutableStateOf(false) }
    var flipped by remember(set.id) { mutableStateOf(false) }
    var done by remember(set.id) { mutableStateOf(setOf<String>()) }
    LaunchedEffect(set.id) { cards = state.studyCards(set.id) }
    val states = cards
    if (states == null) { Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { LoadingIndicatorCompat() }; return }
    val byItem = states.associateBy { it.item_id }
    val due = set.items.filter { it.id !in done && (all || StudyLogic.isDue(byItem[it.id])) }
    val current = due.firstOrNull()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 96.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item { Text(stringResource(R.string.study_due_cards, due.size), style = monoStyle(MaterialTheme.typography.labelLarge), color = MaterialTheme.colorScheme.onSurfaceVariant) }
        if (current != null) {
            item(key = "card" + current.id + flipped) {
                LootySurface(Modifier.fillMaxWidth().heightIn(min = 180.dp), onClick = { flipped = !flipped }) {
                    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(stringResource(if (flipped) R.string.study_back else R.string.study_front), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        ChatMarkdown(if (flipped) StudyLogic.back(current) else current.prompt)
                    }
                }
            }
            item(key = "rate") {
                if (!flipped) Button(onClick = { flipped = true }, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.study_flip)) }
                else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("again" to R.string.study_again, "hard" to R.string.study_hard, "good" to R.string.study_good, "easy" to R.string.study_easy).forEach { (rating, label) ->
                        val m = Modifier.weight(1f)
                        val rate = {
                            flipped = false; done = done + current.id
                            scope.launch { cards = state.reviewCard(set.id, current.id, rating, states) }
                            Unit
                        }
                        if (rating == "good") Button(onClick = rate, modifier = m, contentPadding = PaddingValues(horizontal = 4.dp)) { Text(stringResource(label), maxLines = 1) }
                        else OutlinedButton(onClick = rate, modifier = m, contentPadding = PaddingValues(horizontal = 4.dp)) { Text(stringResource(label), maxLines = 1) }
                    }
                }
            }
        } else item(key = "none") {
            EmptyState(Icons.Outlined.CheckCircle, stringResource(R.string.study_none_due), action = stringResource(R.string.study_review_all), onAction = { all = true; done = emptySet() })
        }
        item(key = "links") { LinksSection(links) }
    }
}

/** Synthèse : sommaire, sections en Markdown, repère « lu » gardé sur l'appareil. */
@Composable
private fun StudySummaryView(state: AppState, set: StudySet, links: List<StudyLink>) {
    var read by remember(set.id) { mutableStateOf(state.studyRead(set.id)) }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val doneCount = set.items.count { it.id in read }
    LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 96.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item(key = "toc") {
            LootySurface(Modifier.fillMaxWidth()) {
                PanelHeader(Icons.Outlined.Checklist, stringResource(R.string.study_toc))
                set.items.forEachIndexed { i, s ->
                    LootyRow(
                        s.prompt.replace("\n", " "), onClick = { scope.launch { list.animateScrollToItem(i + 1) } },
                        leading = { Icon(if (s.id in read) Icons.Outlined.CheckCircle else Icons.Outlined.Circle, null, Modifier.size(18.dp), tint = if (s.id in read) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant) },
                    )
                }
                Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(stringResource(R.string.study_progress, doneCount, set.items.size), style = monoStyle(MaterialTheme.typography.labelMedium), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    QuietBar(if (set.items.isEmpty()) 0f else doneCount.toFloat() / set.items.size)
                }
            }
        }
        items(set.items, key = { it.id }) { s ->
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                ChatMarkdown("## " + s.prompt.replace("\n", " "))
                ChatMarkdown(StudyLogic.back(s))
                TextButton(onClick = { read = state.toggleStudyRead(set.id, s.id) }) {
                    Icon(if (s.id in read) Icons.Outlined.CheckCircle else Icons.Outlined.Circle, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp))
                    Text(stringResource(if (s.id in read) R.string.study_read else R.string.study_mark_read))
                }
                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            }
        }
        item(key = "links") { LinksSection(links) }
    }
}
