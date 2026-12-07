package io.github.untypequicode.looty.ui

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.MoodleLoginActivity
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.api.*
import kotlinx.coroutines.launch
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Moodle : échéances, cours, messages, notifications ; connexion du compte. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MoodleScreen(state: AppState, onBack: () -> Unit, onConversation: (Long, String) -> Unit, onCourse: (Long, String) -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var overview by remember { mutableStateOf<MoodleOverview?>(null) }
    var failed by remember { mutableStateOf(false) }
    var tab by remember { mutableIntStateOf(0) }
    var menu by remember { mutableStateOf(false) }
    var confirmDisconnect by remember { mutableStateOf(false) }
    val snackbar = remember { SnackbarHostState() }
    val synced = stringResource(R.string.moodle_calendar_synced)
    fun reload() { scope.launch { val o = state.moodleOverview(); if (o != null) overview = o else failed = true } }
    LaunchedEffect(Unit) { reload() }
    val conn = overview?.connection
    /** Page du site Moodle ouverte dans l'application, déjà connecté si possible. */
    fun open(url: String?) = openMoodleSite(state, ctx, url)
    /** Reconnexion volontaire (sans déconnecter) : pour ouvrir le site déjà connecté. */
    var reconnecting by remember { mutableStateOf(false) }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        topBar = {
            LootyTopBar(
                "Moodle", onBack = onBack,
                actions = {
                    if (conn != null) {
                        IconButton(onClick = { open(null) }) { Icon(Icons.Outlined.OpenInBrowser, stringResource(R.string.open_moodle)) }
                        IconButton(onClick = { menu = true }) { Icon(Icons.Outlined.MoreVert, null) }
                        DropdownMenu(menu, { menu = false }) {
                            DropdownMenuItem(text = { Text(stringResource(R.string.moodle_sync_calendar)) }, leadingIcon = { Icon(Icons.Outlined.EventRepeat, null) },
                                onClick = { menu = false; state.launch { if (state.moodleSyncCalendar()) snackbar.showSnackbar(synced) } })
                            DropdownMenuItem(text = { Text(stringResource(R.string.moodle_notify)) }, leadingIcon = { Checkbox(conn.notify, null) },
                                onClick = { menu = false; state.launch { if (state.moodleNotify(!conn.notify)) reload() } })
                            DropdownMenuItem(text = { Text(stringResource(R.string.moodle_disconnect), color = MaterialTheme.colorScheme.error) },
                                leadingIcon = { Icon(Icons.Outlined.LinkOff, null, tint = MaterialTheme.colorScheme.error) }, onClick = { menu = false; confirmDisconnect = true })
                        }
                    }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.padding(padding).fillMaxSize()) {
            conn?.let { c -> Text(listOfNotNull(c.site_name, c.full_name).joinToString(" · "), Modifier.padding(horizontal = 20.dp, vertical = 2.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            when {
                overview == null && !failed -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { LoadingIndicatorCompat() }
                overview == null -> EmptyState(Icons.Outlined.CloudOff, stringResource(R.string.error_generic))
                conn == null || reconnecting -> MoodleConnect(state, overview!!) { reconnecting = false; reload() }
                else -> {
                    if (!conn.autologin && conn.last_error == null) Surface(color = MaterialTheme.colorScheme.secondaryContainer, shape = MaterialTheme.shapes.medium, modifier = Modifier.fillMaxWidth().padding(16.dp, 4.dp)) {
                        Row(Modifier.padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(stringResource(R.string.moodle_autologin_hint), Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSecondaryContainer)
                            TextButton(onClick = { reconnecting = true }) { Text(stringResource(R.string.moodle_reconnect)) }
                        }
                    }
                    conn.last_error?.let { e ->
                        Surface(color = MaterialTheme.colorScheme.errorContainer, shape = MaterialTheme.shapes.medium, modifier = Modifier.fillMaxWidth().padding(16.dp, 4.dp)) {
                            Text(if (e.startsWith("moodle_")) errorText(ctx, e) else e, color = MaterialTheme.colorScheme.onErrorContainer, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(12.dp))
                        }
                    }
                    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(R.string.moodle_dashboard, R.string.moodle_deadlines, R.string.moodle_courses, R.string.moodle_messages, R.string.notifications).forEachIndexed { i, label ->
                            LootyChip(stringResource(label), selected = tab == i, onClick = { tab = i })
                        }
                    }
                    when (tab) {
                        0 -> MoodleDashboard(state, open = ::open, goTo = { tab = it }, onCourse = onCourse, onConversation = onConversation)
                        1 -> MoodleList(load = { state.moodleDeadlines() }, empty = R.string.moodle_no_deadlines) { list: List<MoodleDeadline> ->
                            item { MoodlePanel(list.size) {
                                list.forEachIndexed { i, d ->
                                    val c = MaterialTheme.colorScheme
                                    LootyRow(
                                        d.name.orEmpty(), divider = i > 0, onClick = { open(d.url) }, late = d.overdue,
                                        supporting = listOfNotNull(d.course, d.due?.let { mailFullDate(it) }).joinToString(" · ").ifEmpty { null },
                                        leading = { Icon(if (d.module == "quiz") Icons.Outlined.Quiz else Icons.Outlined.Assignment, null, Modifier.size(20.dp), tint = if (d.overdue) c.error else c.onSurfaceVariant) },
                                        trailing = d.action?.let { { Text(it, style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant) } },
                                    )
                                }
                            } }
                        }
                        2 -> CoursesTab(state, onCourse)
                        3 -> MoodleList(load = { state.moodleConversations() }, empty = R.string.moodle_no_messages) { list: List<MoodleConversation> ->
                            item { MoodlePanel(list.size) {
                                list.forEachIndexed { i, c ->
                                    LootyRow(
                                        buildAnnotatedString { withStyle(SpanStyle(fontWeight = if (c.unread > 0) FontWeight.SemiBold else FontWeight.Normal)) { append(c.name) } },
                                        divider = i > 0, onClick = { onConversation(c.id, c.name) },
                                        supporting = ((if (c.last_from_me == true) stringResource(R.string.you_prefix) else "") + c.last_text.orEmpty()).ifEmpty { null },
                                        meta = c.last_time?.let { relativeTime(it, ctx) },
                                        leading = { Avatar(c.name, 36.dp) },
                                        trailing = if (c.unread > 0) { { Badge { Text("${c.unread}") } } } else null,
                                    )
                                }
                            } }
                        }
                        else -> MoodleList(load = { state.moodleNotifications().map { it.notifications } }, empty = R.string.inbox_empty) { list: List<MoodleNotif> ->
                            item { MoodlePanel(list.size) {
                                list.forEachIndexed { i, n ->
                                    val c = MaterialTheme.colorScheme
                                    LootyRow(
                                        buildAnnotatedString { withStyle(SpanStyle(fontWeight = if (!n.read) FontWeight.SemiBold else FontWeight.Normal)) { append(n.subject.orEmpty()) } },
                                        divider = i > 0, onClick = if (n.url != null) { { open(n.url) } } else null,
                                        supporting = listOfNotNull(n.text?.takeIf { it.isNotBlank() }, n.time?.let { relativeTime(it, ctx) }).joinToString("\n").ifEmpty { null },
                                        leading = { Icon(Icons.Outlined.Notifications, null, Modifier.size(20.dp), tint = if (n.read) c.onSurfaceVariant else c.primary) },
                                    )
                                }
                            } }
                        }
                    }
                }
            }
        }
    }
    if (confirmDisconnect) AlertDialog(
        onDismissRequest = { confirmDisconnect = false },
        title = { Text(stringResource(R.string.moodle_disconnect_title)) },
        text = { Text(stringResource(R.string.moodle_disconnect_message)) },
        confirmButton = { TextButton(onClick = { confirmDisconnect = false; state.launch { if (state.moodleDisconnect()) reload() } }) { Text(stringResource(R.string.moodle_disconnect), color = MaterialTheme.colorScheme.error) } },
        dismissButton = { TextButton(onClick = { confirmDisconnect = false }) { Text(stringResource(R.string.cancel)) } },
    )
}

/** Liste chargée depuis Moodle (à la demande), avec erreur lisible et « tirer pour actualiser ». */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun <T> MoodleList(load: suspend () -> Result<List<T>>, empty: Int, content: androidx.compose.foundation.lazy.LazyListScope.(List<T>) -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var list by remember { mutableStateOf<List<T>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    fun reload() { scope.launch { loading = true; load().onSuccess { list = it; error = null }.onFailure { error = errorText(ctx, it) }; loading = false } }
    LaunchedEffect(Unit) { reload() }
    PullToRefreshBox(isRefreshing = loading && list != null, onRefresh = { reload() }, modifier = Modifier.fillMaxSize()) {
        val l = list
        when {
            l == null && error != null -> EmptyState(Icons.Outlined.CloudOff, error!!)
            l == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { LoadingIndicatorCompat() }
            else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 96.dp)) {
                if (l.isEmpty()) item { EmptyState(Icons.Outlined.Inbox, stringResource(empty)) }
                content(l)
            }
        }
    }
}

/**
 * Connexion du compte Moodle : par la page de connexion de l'université (SSO), ou par
 * identifiant et mot de passe pour les comptes locaux.
 */
@Composable
private fun MoodleConnect(state: AppState, overview: MoodleOverview, onConnected: () -> Unit) {
    val ctx = LocalContext.current
    var site by remember { mutableStateOf<MoodleSite?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var username by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    LaunchedEffect(Unit) { state.moodleSite().onSuccess { site = it }.onFailure { error = errorText(ctx, it) } }
    fun connect(body: kotlinx.serialization.json.JsonObject) {
        busy = true; error = null
        state.launch { state.moodleConnect(body).onSuccess { onConnected() }.onFailure { error = errorText(ctx, it) }; busy = false }
    }
    val login = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val link = if (r.resultCode == android.app.Activity.RESULT_OK) r.data?.getStringExtra(MoodleLoginActivity.EXTRA_LINK) else null
        if (link != null) connect(buildJsonObject { put("token", link) })
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Icon(Icons.Outlined.School, null, Modifier.size(48.dp), tint = MaterialTheme.colorScheme.primary)
        Text(stringResource(R.string.moodle_connect_title), style = MaterialTheme.typography.headlineSmall)
        Text(stringResource(R.string.moodle_connect_hint, site?.site_name ?: overview.url ?: overview.default_url), color = MaterialTheme.colorScheme.onSurfaceVariant)
        error?.let {
            Surface(color = MaterialTheme.colorScheme.errorContainer, shape = MaterialTheme.shapes.medium, modifier = Modifier.fillMaxWidth()) {
                Text(it, color = MaterialTheme.colorScheme.onErrorContainer, modifier = Modifier.padding(12.dp))
            }
        }
        if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
        Button(enabled = site?.launch_url != null && !busy, onClick = {
            login.launch(Intent(ctx, MoodleLoginActivity::class.java).putExtra(MoodleLoginActivity.EXTRA_URL, site!!.launch_url))
        }, modifier = Modifier.fillMaxWidth()) { Icon(Icons.Outlined.Login, null); Spacer(Modifier.width(8.dp)); Text(stringResource(R.string.moodle_sign_in)) }
        HorizontalDivider()
        Text(stringResource(R.string.moodle_local_account), style = MaterialTheme.typography.titleSmall)
        OutlinedTextField(username, { username = it }, singleLine = true, label = { Text(stringResource(R.string.mail_username)) }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(password, { password = it }, singleLine = true, label = { Text(stringResource(R.string.mail_password)) }, modifier = Modifier.fillMaxWidth(),
            visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password))
        OutlinedButton(enabled = username.isNotBlank() && password.isNotEmpty() && !busy, onClick = { connect(buildJsonObject { put("username", username.trim()); put("password", password) }) },
            modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.moodle_connect)) }
    }
}

/** Conversation Moodle : messages et réponse. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MoodleConversationScreen(state: AppState, id: Long, name: String, onBack: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var thread by remember { mutableStateOf<MoodleThread?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var text by remember { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    val list = rememberLazyListState()
    fun reload() { scope.launch { state.moodleThread(id).onSuccess { thread = it }.onFailure { error = errorText(ctx, it) } } }
    LaunchedEffect(id) { reload() }
    LaunchedEffect(thread?.messages?.size) { thread?.messages?.size?.takeIf { it > 0 }?.let { list.scrollToItem(it - 1) } }
    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        topBar = { LootyDetailBar(name, onBack = onBack) },
        bottomBar = {
            val divider = MaterialTheme.colorScheme.outlineVariant
            Surface(color = MaterialTheme.colorScheme.background) {
                Row(Modifier.drawBehind { drawLine(divider, Offset(0f, 0f), Offset(size.width, 0f), 1.dp.toPx()) }.navigationBarsPadding().imePadding().padding(12.dp, 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(text, { text = it }, placeholder = { Text(stringResource(R.string.reply_placeholder)) }, modifier = Modifier.weight(1f), maxLines = 5)
                    Spacer(Modifier.width(8.dp))
                    FilledIconButton(enabled = text.isNotBlank() && !sending, onClick = {
                        sending = true
                        scope.launch { if (state.moodleSend(id, text.trim())) { text = ""; reload() }; sending = false }
                    }) { Icon(Icons.AutoMirrored.Filled.Send, stringResource(R.string.send)) }
                }
            }
        },
    ) { padding ->
        val t = thread
        when {
            t == null && error != null -> Box(Modifier.padding(padding)) { EmptyState(Icons.Outlined.CloudOff, error!!) }
            t == null -> Box(Modifier.padding(padding).fillMaxSize(), contentAlignment = Alignment.Center) { LoadingIndicatorCompat() }
            else -> LazyColumn(Modifier.padding(padding).fillMaxSize(), state = list, contentPadding = PaddingValues(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(t.messages, key = { it.id }) { m ->
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = if (m.mine) Arrangement.End else Arrangement.Start) {
                        Column(Modifier.widthIn(max = 300.dp).clip(MaterialTheme.shapes.large)
                            .background(if (m.mine) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainerHigh).padding(12.dp)) {
                            if (!m.mine) Text(m.from, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                            HtmlBlocks(state, m.html)
                            m.time?.let { Text(relativeTime(it, ctx), style = monoStyle(MaterialTheme.typography.labelSmall), color = MaterialTheme.colorScheme.onSurfaceVariant) }
                        }
                    }
                }
            }
        }
    }
}

/** Panneau d'une liste Moodle : une [LootySurface] qui contient des [LootyRow], sans doublon de carte. */
@Composable
private fun MoodlePanel(count: Int, content: @Composable ColumnScope.() -> Unit) {
    if (count > 0) LootySurface(Modifier.fillMaxWidth(), content = content)
}
