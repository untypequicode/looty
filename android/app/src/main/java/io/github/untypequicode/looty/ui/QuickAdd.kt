package io.github.untypequicode.looty.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Event
import androidx.compose.material.icons.outlined.UnfoldMore
import androidx.compose.material.icons.outlined.ViewKanban
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset

/** Ajout rapide d'une tâche : titre, tableau, échéance, « m'assigner ». */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QuickAddSheet(state: AppState, onDismiss: () -> Unit, onCreated: () -> Unit) {
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    var title by remember { mutableStateOf("") }
    var boardId by remember { mutableStateOf(state.lastBoard?.takeIf { id -> state.boards.any { it.id == id } } ?: state.boards.firstOrNull()?.id) }
    var due by remember { mutableStateOf<LocalDate?>(null) }
    var assignMe by remember { mutableStateOf(true) }
    /** Tâche personnelle : visible de soi seul. */
    var personal by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var pickDate by remember { mutableStateOf(false) }
    var boardMenu by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }

    fun submit() {
        val b = boardId ?: return
        if (title.isBlank() || busy) return
        busy = true
        scope.launch {
            state.createTask(b, title, due, assignMe, personal = personal).onSuccess { onCreated() }
            busy = false
        }
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheet, containerColor = MaterialTheme.colorScheme.surfaceContainerHigh) {
        NoNavScrim()
        Column(Modifier.padding(bottom = 16.dp).imePadding()) {
            Text(displayCase(stringResource(R.string.new_task)), style = MaterialTheme.typography.headlineSmall, modifier = Modifier.padding(horizontal = 20.dp))
            Spacer(Modifier.height(16.dp))
            OutlinedTextField(
                value = title, onValueChange = { title = it }, placeholder = { Text(stringResource(R.string.task_title)) },
                singleLine = true, modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp).focusRequester(focus),
                textStyle = MaterialTheme.typography.bodyLarge, shape = MaterialTheme.shapes.medium,
                colors = OutlinedTextFieldDefaults.colors(unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { submit() }),
            )
            Spacer(Modifier.height(12.dp))
            // Tableau : ligne à filet fin, le choix à droite.
            Box {
                LootyRow(
                    stringResource(R.string.board), onClick = { boardMenu = true }, divider = false,
                    leading = { Icon(Icons.Outlined.ViewKanban, null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant) },
                    trailing = {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(state.boards.firstOrNull { it.id == boardId }?.name ?: "–", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                            Icon(Icons.Outlined.UnfoldMore, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    },
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
                DropdownMenu(expanded = boardMenu, onDismissRequest = { boardMenu = false }) {
                    state.boards.forEach { b -> DropdownMenuItem(text = { Text(b.name) }, onClick = { boardId = b.id; boardMenu = false }) }
                }
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Row(Modifier.padding(start = 20.dp, top = 12.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Outlined.Event, null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                Spacer(Modifier.width(12.dp))
                Text(stringResource(R.string.due), style = MaterialTheme.typography.bodyLarge)
            }
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val today = LocalDate.now()
                listOf(null to R.string.no_due, today to R.string.today, today.plusDays(1) to R.string.tomorrow, today.plusDays(7) to R.string.next_week).forEach { (d, label) ->
                    LootyChip(stringResource(label), selected = due == d, onClick = { due = d })
                }
                val custom = due?.takeIf { it != today && it != today.plusDays(1) && it != today.plusDays(7) }
                LootyChip(custom?.let { dayLabel(it) } ?: stringResource(R.string.pick_date), selected = custom != null, icon = Icons.Outlined.CalendarMonth, onClick = { pickDate = true })
            }
            Spacer(Modifier.height(8.dp))
            SwitchRow(stringResource(R.string.assign_me), assignMe, { assignMe = it })
            if (!state.isPersonalSpace) SwitchRow(stringResource(R.string.personal_create), personal, { personal = it })
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 12.dp), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) }
                Spacer(Modifier.width(8.dp))
                Button(onClick = ::submit, enabled = title.isNotBlank() && boardId != null && !busy) { Text(stringResource(R.string.create)) }
            }
        }
    }
    if (pickDate) {
        val dp = rememberDatePickerState(initialSelectedDateMillis = (due ?: LocalDate.now()).atStartOfDay().toInstant(ZoneOffset.UTC).toEpochMilli())
        DatePickerDialog(
            onDismissRequest = { pickDate = false },
            confirmButton = { TextButton(onClick = { dp.selectedDateMillis?.let { due = Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate() }; pickDate = false }) { Text("OK") } },
            dismissButton = { TextButton(onClick = { pickDate = false }) { Text(stringResource(R.string.cancel)) } },
        ) { DatePicker(dp) }
    }
}
