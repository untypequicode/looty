package io.github.untypequicode.looty.ui

import android.content.Intent
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Dns
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.Instance
import io.github.untypequicode.looty.InstanceActions
import io.github.untypequicode.looty.Instances
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.SetupActivity
import io.github.untypequicode.looty.switchTo
import kotlinx.coroutines.launch

/**
 * Instances connues de l'app : en changer, en ajouter une, en retirer une (ADR 0017). Chaque instance
 * garde ses données (session, copie hors ligne, notifications, widgets) ; la retirer les efface.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InstancesScreen(onBack: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var tick by remember { mutableIntStateOf(0) }
    val instances = remember(tick) { Instances.all(ctx) }
    val active = remember(tick) { Instances.activeId(ctx) }
    var removing by remember { mutableStateOf<Instance?>(null) }
    var busy by remember { mutableStateOf(false) }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        topBar = { LootyTopBar(stringResource(R.string.instances_title), onBack = onBack) },
    ) { padding ->
        val colors = MaterialTheme.colorScheme
        LazyColumn(Modifier.padding(padding).fillMaxSize(), contentPadding = PaddingValues(top = 4.dp, bottom = 96.dp)) {
            item { Text(stringResource(R.string.instances_hint), color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp)) }
            item { SectionHeader(stringResource(R.string.instances_title), count = instances.size) }
            item {
                LootySurface(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                    instances.forEachIndexed { n, i ->
                        val isActive = i.id == active
                        LootyRow(
                            i.origin.substringAfter("://"), divider = n > 0, onClick = if (!isActive && !busy) { { Instances.switchTo(ctx, i.id) } } else null,
                            supporting = if (isActive) stringResource(R.string.instances_active) else null,
                            leading = { Icon(if (isActive) Icons.Outlined.Check else Icons.Outlined.Dns, null, Modifier.size(20.dp), tint = if (isActive) colors.primary else colors.onSurfaceVariant) },
                            trailing = { IconButton(onClick = { removing = i }, enabled = !busy) { Icon(Icons.Outlined.Delete, stringResource(R.string.instances_remove), tint = colors.onSurfaceVariant) } },
                        )
                    }
                    LootyRow(
                        stringResource(R.string.instances_add), onClick = { ctx.startActivity(Intent(ctx, SetupActivity::class.java)) },
                        leading = { Icon(Icons.Outlined.Add, null, Modifier.size(20.dp), tint = colors.onSurfaceVariant) },
                    )
                }
            }
        }
    }

    removing?.let { i ->
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text(stringResource(R.string.instances_remove_title, i.origin.substringAfter("://"))) },
            text = { Text(stringResource(R.string.instances_remove_body)) },
            confirmButton = {
                TextButton(onClick = {
                    removing = null
                    busy = true
                    scope.launch {
                        val next = InstanceActions.remove(ctx, i.id)
                        busy = false
                        when {
                            // Plus aucune instance : retour à la saisie du serveur.
                            next == null -> ctx.startActivity(Intent(ctx, SetupActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK))
                            // L'instance retirée était celle de l'écran : repartir sur l'active.
                            i.id == active -> Instances.switchTo(ctx, next.id)
                            else -> tick++
                        }
                    }
                }) { Text(stringResource(R.string.instances_remove)) }
            },
            dismissButton = { TextButton(onClick = { removing = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}
