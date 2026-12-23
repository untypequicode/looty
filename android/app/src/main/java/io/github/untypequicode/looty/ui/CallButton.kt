package io.github.untypequicode.looty.ui

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Call
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.Modifier
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.call.CallActivity
import io.github.untypequicode.looty.call.CallLink
import kotlinx.coroutines.delay

/**
 * Lancer ou rejoindre l'appel d'une page, d'un projet ou de l'espace, avec le nombre de personnes déjà présentes. Absent
 * tant que le serveur n'a pas répondu : appels désactivés, serveur trop ancien, hors ligne ou élément inaccessible.
 */
@Composable
fun CallButton(state: AppState, kind: String, id: String, title: String) {
    val ws = state.ws ?: return
    val ctx = LocalContext.current
    val link = CallLink(ws, kind, id, title)
    var people by remember(kind, id) { mutableStateOf<List<String>?>(null) }
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(kind, id) {
        // Écran visible seulement : une lecture tout de suite, puis toutes les 15 s.
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) { while (true) { people = state.callPeople(link); delay(15_000) } }
    }
    val present = people ?: return
    val label = if (present.isEmpty()) stringResource(R.string.call_start) else pluralStringResource(R.plurals.call_join, present.size, present.size)
    IconButton(onClick = { CallActivity.open(ctx, link) }, modifier = Modifier.semantics { contentDescription = label }) {
        BadgedBox(badge = { if (present.isNotEmpty()) Badge(containerColor = MaterialTheme.colorScheme.primary, contentColor = MaterialTheme.colorScheme.onPrimary) { Text("${present.size}") } }) {
            Icon(Icons.Outlined.Call, null, tint = if (present.isNotEmpty()) MaterialTheme.colorScheme.primary else LocalContentColor.current)
        }
    }
}
