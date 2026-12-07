package io.github.untypequicode.looty

import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.core.content.IntentCompat
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.ui.res.painterResource
import io.github.untypequicode.looty.ui.LootySurface
import io.github.untypequicode.looty.ui.displayCase
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import io.github.untypequicode.looty.ui.Html
import io.github.untypequicode.looty.ui.LoadingIndicatorCompat
import io.github.untypequicode.looty.ui.LootyTheme
import io.github.untypequicode.looty.ui.NoNavScrim
import io.github.untypequicode.looty.ui.Paths
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Fichier reçu d'une autre application, lu en mémoire pour l'envoi. */
class SharedFile(val name: String, val mime: String, val bytes: ByteArray)

private const val MAX_FILE = 25L * 1024 * 1024

/** Lit au plus [max] + 1 octets (au-delà, le fichier est trop gros) ; readNBytes n'existe qu'à partir d'Android 13. */
private fun java.io.InputStream.readAtMost(max: Int): ByteArray {
    val out = java.io.ByteArrayOutputStream()
    val buf = ByteArray(64 * 1024)
    while (out.size() <= max) {
        val n = read(buf, 0, minOf(buf.size, max + 1 - out.size()))
        if (n < 0) break
        out.write(buf, 0, n)
    }
    return out.toByteArray()
}

/**
 * « Partager » vers Looty : le texte ou le lien reçu d'une autre application devient une
 * tâche (dans le tableau choisi) ou un document. Écran translucide : une feuille au-dessus
 * de l'application d'où vient le partage.
 */
class ShareActivity : ComponentActivity() {
    private val state: AppState by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val text = intent.getStringExtra(Intent.EXTRA_TEXT)?.trim().orEmpty()
        val subject = intent.getStringExtra(Intent.EXTRA_SUBJECT)?.trim().orEmpty()
        val uris: List<Uri> = (IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
            ?: listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))).take(10)
        if (Config.server(this) == null || text.isEmpty() && subject.isEmpty() && uris.isEmpty()) {
            Toast.makeText(this, R.string.share_nothing, Toast.LENGTH_SHORT).show()
            finish()
            return
        }
        // Lien vers une page de l'instance de l'app : la feuille propose d'abord de l'ouvrir (ADR 0004).
        val page = if (uris.isEmpty()) InstanceLinks.sharedPage(text, Config.server(this)) else null
        if (savedInstanceState == null) state.start()
        setContent {
            LootyTheme {
                ShareSheet(state, subject, text, uris, onOpen = page?.let { {
                    startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(InstanceLinks.appLink(page)), this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                    finish()
                } }, onClose = { finish() })
            }
        }
    }
}

private fun fileName(ctx: android.content.Context, uri: Uri): String =
    runCatching {
        ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    }.getOrNull() ?: uri.lastPathSegment ?: "file"

/** Fichier choisi ou partagé → contenu à envoyer ; null s'il est illisible ou dépasse 25 Mo. */
fun readSharedFile(ctx: android.content.Context, uri: Uri): SharedFile? = runCatching {
    val bytes = ctx.contentResolver.openInputStream(uri)?.use { it.readAtMost(MAX_FILE.toInt()) } ?: return@runCatching null
    if (bytes.size > MAX_FILE) null else SharedFile(fileName(ctx, uri), ctx.contentResolver.getType(uri) ?: "application/octet-stream", bytes)
}.getOrNull()

/** [onOpen] : ouvre la page partagée dans l'app ; null si le partage n'est pas un lien de l'instance de l'app. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ShareSheet(state: AppState, subject: String, text: String, uris: List<Uri>, onOpen: (() -> Unit)?, onClose: () -> Unit) {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    // Titre proposé : l'objet du partage, sinon la première ligne du texte.
    val names = remember { uris.map { fileName(ctx, it) } }
    val suggested = remember { (subject.ifEmpty { text.lineSequence().firstOrNull { it.isNotBlank() }.orEmpty() }.ifEmpty { names.firstOrNull().orEmpty() }).take(120) }
    var title by remember { mutableStateOf(suggested) }
    var asDoc by remember { mutableStateOf(false) }
    var boardId by remember(state.boards) { mutableStateOf(state.lastBoard?.takeIf { id -> state.boards.any { it.id == id } } ?: state.boards.firstOrNull()?.id) }
    var boardMenu by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    val ready = state.session is Session.Ready
    val saved = stringResource(R.string.share_saved)

    fun submit() {
        if (title.isBlank() || busy) return
        busy = true; failed = false
        scope.launch {
            // Le texte complet va dans la description / le corps, sauf s'il se résume au titre.
            val body = text.takeIf { it.isNotBlank() && it != title.trim() }?.let { Html.fromPlain(it) }
            val result = if (asDoc) state.createPage(title.trim(), Html.fromPlain(text.ifBlank { subject }))
            else boardId?.let { b -> state.createTask(b, title, null, assignMe = true, description = body) } ?: Result.failure(IllegalStateException("no_board"))
            var lost = 0
            val taskId = result.getOrNull()
            if (taskId != null && !asDoc && uris.isNotEmpty()) {
                // Lecture des fichiers hors du fil principal ; au-delà de 25 Mo un fichier est écarté.
                val files = withContext(Dispatchers.IO) {
                    uris.mapIndexedNotNull { i, u ->
                        runCatching {
                            val bytes = ctx.contentResolver.openInputStream(u)?.use { it.readAtMost(MAX_FILE.toInt()) } ?: return@runCatching null
                            if (bytes.size > MAX_FILE) null else SharedFile(names[i], ctx.contentResolver.getType(u) ?: "application/octet-stream", bytes)
                        }.onFailure { android.util.Log.w("LootyShare", "cannot read $u", it) }.getOrNull()
                    }
                }
                lost = (uris.size - files.size) + state.attachFiles(taskId, files)
            }
            busy = false
            result.onSuccess {
                android.widget.Toast.makeText(ctx, if (lost > 0) ctx.getString(R.string.share_files_lost, lost) else saved, android.widget.Toast.LENGTH_LONG).show()
                onClose()
            }.onFailure { failed = true }
        }
    }

    ModalBottomSheet(onDismissRequest = onClose, sheetState = sheet, containerColor = MaterialTheme.colorScheme.surface, shape = MaterialTheme.shapes.extraLarge.copy(bottomStart = CornerSize(0.dp), bottomEnd = CornerSize(0.dp))) {
        NoNavScrim()
        Column(Modifier.padding(horizontal = 20.dp).padding(bottom = 24.dp).imePadding().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Image(painterResource(R.drawable.ic_logo_mark), contentDescription = null, modifier = Modifier.size(28.dp))
                Spacer(Modifier.width(12.dp))
                Text(displayCase(stringResource(R.string.share_title)), style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onSurface)
            }
            // Ouvrir la page ne demande ni droits ni réseau : proposé en premier dans tous les cas
            // (déconnecté, l'app demande la connexion puis ouvre la page).
            if (onOpen != null) Button(onClick = onOpen, shape = MaterialTheme.shapes.medium, modifier = Modifier.fillMaxWidth().height(48.dp)) { Text(stringResource(R.string.share_open_page)) }
            when (state.session) {
                is Session.NeedLogin, is Session.NeedServer -> {
                    Text(stringResource(R.string.share_sign_in), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Button(onClick = { ctx.startActivity(Intent(ctx, MainActivity::class.java)); onClose() }) { Text(stringResource(R.string.sign_in)) }
                }
                is Session.Offline -> {
                    Text(stringResource(R.string.offline_hint), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Button(onClick = { state.start() }) { Text(stringResource(R.string.retry)) }
                }
                is Session.Loading -> Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) { LoadingIndicatorCompat() }
                is Session.Ready -> {
                    val canTask = state.canEditBoards
                    val canDoc = state.canEditDocs
                    LaunchedEffect(canTask, canDoc) { if (!canTask && canDoc && uris.isEmpty()) asDoc = true }
                    if (!canTask && (uris.isNotEmpty() || !canDoc)) Text(stringResource(R.string.share_no_rights), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    else {
                        Text((text.ifEmpty { subject }).ifEmpty { names.joinToString(", ") }, maxLines = 3, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        if (uris.isNotEmpty() && text.isNotEmpty()) Text(names.joinToString(", "), maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        if (canTask && canDoc && uris.isEmpty()) SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                            SegmentedButton(selected = !asDoc, onClick = { asDoc = false }, shape = SegmentedButtonDefaults.itemShape(0, 2)) { Text(stringResource(R.string.share_as_task)) }
                            SegmentedButton(selected = asDoc, onClick = { asDoc = true }, shape = SegmentedButtonDefaults.itemShape(1, 2)) { Text(stringResource(R.string.share_as_doc)) }
                        }
                        OutlinedTextField(
                            value = title, onValueChange = { title = it }, label = { Text(stringResource(if (asDoc) R.string.doc_title else R.string.task_title)) },
                            singleLine = true, shape = MaterialTheme.shapes.medium, modifier = Modifier.fillMaxWidth().focusRequester(focus),
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { submit() }),
                        )
                        if (!asDoc) ExposedDropdownMenuBox(expanded = boardMenu, onExpandedChange = { boardMenu = it }) {
                            OutlinedTextField(
                                value = state.boards.firstOrNull { it.id == boardId }?.name ?: "", onValueChange = {}, readOnly = true, shape = MaterialTheme.shapes.medium,
                                label = { Text(stringResource(R.string.board)) }, trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(boardMenu) },
                                modifier = Modifier.fillMaxWidth().menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable),
                            )
                            ExposedDropdownMenu(expanded = boardMenu, onDismissRequest = { boardMenu = false }) {
                                state.boards.forEach { b -> DropdownMenuItem(text = { Text(b.name) }, onClick = { boardId = b.id; boardMenu = false }) }
                            }
                        }
                        if (failed) Text(stringResource(R.string.share_failed), color = MaterialTheme.colorScheme.error)
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
                            TextButton(onClick = onClose) { Text(stringResource(R.string.cancel)) }
                            Spacer(Modifier.width(8.dp))
                            // Avec « Ouvrir dans Looty » au-dessus, créer devient l'action secondaire.
                            Button(
                                onClick = ::submit, enabled = title.isNotBlank() && !busy && (asDoc || boardId != null),
                                colors = if (onOpen != null) ButtonDefaults.filledTonalButtonColors() else ButtonDefaults.buttonColors(),
                            ) { Text(stringResource(R.string.create)) }
                        }
                    }
                }
            }
        }
    }
}
