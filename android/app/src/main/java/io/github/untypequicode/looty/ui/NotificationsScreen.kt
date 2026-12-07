package io.github.untypequicode.looty.ui

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.OpenInNew
import androidx.compose.material.icons.outlined.NotificationsActive
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.push.Notifier
import io.github.untypequicode.looty.push.Push
import io.github.untypequicode.looty.push.PushMode
import io.github.untypequicode.looty.push.PushStore
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/**
 * Notifications de cet appareil : push instantané (UnifiedPush), vérification périodique ou rien.
 * Les évènements qui notifient se règlent dans les réglages de l'espace (site).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NotificationsScreen(state: AppState, onBack: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val snackbar = remember { SnackbarHostState() }
    // Les réglages changent hors de l'écran (adresse reçue par le service) : relus régulièrement.
    var tick by remember { mutableIntStateOf(0) }
    // Retour des réglages d'Android : état des canaux relu.
    var resumed by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(Unit) { resumed++; onPauseOrDispose {} }
    LaunchedEffect(Unit) { while (true) { delay(1200); tick++ } }
    val mode = remember(tick) { PushStore.mode(ctx) }
    val registered = remember(tick) { PushStore.subscriptionId(ctx) != null }
    val error = remember(tick) { PushStore.error(ctx) }
    val allowed = remember(tick) { Notifier.permitted(ctx) }
    val distributors = remember { Push.distributors(ctx) }
    val distributorName = remember(tick) { Push.distributorName(ctx) }
    val ws = state.ws

    val askPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { tick++ }
    fun allow() {
        if (Build.VERSION.SDK_INT >= 33) askPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
        else ctx.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName))
    }
    val failed = stringResource(R.string.push_failed)
    val noDistributor = stringResource(R.string.push_no_distributor)
    val tested = stringResource(R.string.push_test_sent)
    val testNone = stringResource(R.string.push_test_none)
    val testErr = stringResource(R.string.push_test_error)

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        topBar = { LootyTopBar(stringResource(R.string.notifications), onBack = onBack) },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        val colors = MaterialTheme.colorScheme
        LazyColumn(Modifier.padding(padding).fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
            if (!allowed) item {
                Surface(Modifier.padding(horizontal = 16.dp, vertical = 8.dp).fillMaxWidth(), shape = MaterialTheme.shapes.medium, color = colors.errorContainer, contentColor = colors.onErrorContainer) {
                    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(stringResource(R.string.push_blocked), style = MaterialTheme.typography.titleSmall)
                        Text(stringResource(R.string.push_blocked_hint), style = MaterialTheme.typography.bodyMedium)
                        Button(onClick = { allow() }) { Text(stringResource(R.string.push_allow)) }
                    }
                }
            }
            item { SectionHeader(stringResource(R.string.push_how)) }
            // Push instantané
            item {
                HintRow(
                    stringResource(R.string.push_unified),
                    supporting = when {
                        mode == PushMode.UNIFIED_PUSH && registered -> stringResource(R.string.push_unified_on, distributorName ?: "UnifiedPush")
                        mode == PushMode.UNIFIED_PUSH && error == null -> stringResource(R.string.push_registering)
                        distributors.isEmpty() -> stringResource(R.string.push_unified_missing)
                        else -> stringResource(R.string.push_unified_hint)
                    },
                    divider = false,
                    leading = { RadioButton(selected = mode == PushMode.UNIFIED_PUSH, onClick = null) },
                    onClick = {
                        val activity = ctx.activity() ?: return@HintRow
                        if (distributors.isEmpty()) { scope.launch { snackbar.showSnackbar(noDistributor) }; return@HintRow }
                        if (!allowed) allow()
                        Push.enableUnifiedPush(activity) { ok -> tick++; if (!ok) scope.launch { snackbar.showSnackbar(failed) } }
                    },
                )
            }
            if (distributors.isEmpty()) item {
                TextButton(onClick = { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://unifiedpush.org/users/distributors/"))) }, modifier = Modifier.padding(start = 56.dp)) {
                    Icon(Icons.AutoMirrored.Outlined.OpenInNew, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp)); Text(stringResource(R.string.push_get_app))
                }
            } else if (mode == PushMode.UNIFIED_PUSH && distributors.size > 1) item {
                TextButton(onClick = { ctx.activity()?.let { a -> Push.pickDistributor(a) { tick++ } } }, modifier = Modifier.padding(start = 56.dp)) { Text(stringResource(R.string.push_change_app)) }
            }
            // Vérification périodique
            item {
                HintRow(
                    stringResource(R.string.push_polling), supporting = stringResource(R.string.push_polling_hint),
                    leading = { RadioButton(selected = mode == PushMode.POLLING, onClick = null) },
                    onClick = { if (!allowed) allow(); Push.enablePolling(ctx); tick++ },
                )
            }
            item {
                HintRow(
                    stringResource(R.string.push_off),
                    leading = { RadioButton(selected = mode == PushMode.OFF, onClick = null) },
                    onClick = { Push.disable(ctx); tick++ },
                )
            }
            if (error != null && mode != PushMode.OFF) item {
                Text(stringResource(R.string.push_error, error), color = colors.error, style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp))
            }
            if (mode != PushMode.OFF) item {
                HintRow(
                    stringResource(R.string.push_test),
                    leading = { Icon(Icons.Outlined.NotificationsActive, null, Modifier.size(20.dp), tint = colors.onSurfaceVariant) },
                    onClick = {
                        scope.launch {
                            if (mode == PushMode.UNIFIED_PUSH) {
                                val sent = runCatching { Push.serverTest(ctx) }
                                snackbar.showSnackbar(sent.fold({ if (it > 0) tested else testNone }, { testErr }))
                            } else {
                                Notifier.show(ctx, "Looty", ctx.getString(R.string.push_test_body), null, "test")
                            }
                        }
                    },
                )
            }
            // Canaux Android : son, vibration et importance réglés par type de notification.
            if (Build.VERSION.SDK_INT >= 26) {
                item {
                    HintRow(
                        stringResource(R.string.ch_settings), supporting = stringResource(R.string.ch_settings_hint),
                        leading = { Icon(Icons.Outlined.Tune, null, Modifier.size(20.dp), tint = colors.onSurfaceVariant) },
                        trailing = { Icon(Icons.AutoMirrored.Outlined.OpenInNew, null, Modifier.size(18.dp), tint = colors.onSurfaceVariant) },
                        onClick = {
                            Notifier.ensureChannels(ctx)
                            ctx.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName))
                        },
                    )
                }
                items(Notifier.Kind.entries.size) { i ->
                    val k = Notifier.Kind.entries[i]
                    val on = remember(tick, resumed) { Notifier.channelEnabled(ctx, k) }
                    HintRow(
                        stringResource(k.title), supporting = stringResource(k.hint),
                        modifier = Modifier.padding(start = 32.dp),
                        trailing = if (!on) ({ Text(stringResource(R.string.ch_off), color = colors.error, style = MaterialTheme.typography.labelMedium) }) else null,
                        onClick = {
                            Notifier.ensureChannels(ctx)
                            ctx.startActivity(
                                Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                                    .putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName)
                                    .putExtra(Settings.EXTRA_CHANNEL_ID, Notifier.channelId(k, io.github.untypequicode.looty.Instances.activeId(ctx))),
                            )
                        },
                    )
                }
            }
            if (ws != null) item {
                HorizontalDivider(Modifier.padding(top = 8.dp), color = colors.outlineVariant)
                NotificationPrefsSection(state)
            }
        }
    }
}

/** Ligne de réglage à filet fin dont le texte d'aide peut passer sur plusieurs lignes (celui de [LootyRow] est tronqué à une ligne). */
@Composable
private fun HintRow(
    title: String, modifier: Modifier = Modifier, onClick: (() -> Unit)? = null, supporting: String? = null,
    leading: (@Composable () -> Unit)? = null, trailing: (@Composable () -> Unit)? = null, divider: Boolean = true,
) {
    val colors = MaterialTheme.colorScheme
    Column(modifier) {
        if (divider) HorizontalDivider(color = colors.outlineVariant)
        Row(
            Modifier.fillMaxWidth().let { if (onClick != null) it.clickable(onClick = onClick) else it }.padding(horizontal = 16.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (leading != null) { leading(); Spacer(Modifier.width(12.dp)) }
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.bodyLarge, color = colors.onSurface)
                if (supporting != null) Text(supporting, style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
            }
            if (trailing != null) { Spacer(Modifier.width(8.dp)); trailing() }
        }
    }
}
