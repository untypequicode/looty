package io.github.untypequicode.looty.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.NotificationsNone
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import io.github.untypequicode.looty.AppState
import io.github.untypequicode.looty.R
import kotlinx.serialization.json.jsonPrimitive

/**
 * Boîte de réception : un fil de lignes à filet fin (avatar, texte, heure en mono), les non lues en gras avec un point
 * d'accent. Le titre est celui de la barre de l'onglet.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InboxScreen(state: AppState, padding: PaddingValues) {
    val ctx = LocalContext.current
    val ws = state.ws ?: return
    val list = state.inbox.data.orEmpty()
    val opener = LocalOpener.current
    PullToRefreshBox(isRefreshing = state.inbox.loading && state.inbox.data != null, onRefresh = { state.loadInbox() }, modifier = Modifier.padding(padding)) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
            if (list.isEmpty() && state.inbox.loading) item(key = "skeleton") { SkeletonRows(5) }
            if (list.isEmpty() && !state.inbox.loading) item(key = "empty") { EmptyState(Icons.Outlined.NotificationsNone, stringResource(R.string.inbox_empty)) }
            itemsIndexed(list, key = { _, it -> it.id }) { index, n ->
                val unread = n.read_at == null
                val title = n.data["title"]?.jsonPrimitive?.content ?: ""
                // E-mail : l'expéditeur à la place de « Nouveau message ».
                val from = n.data["from"]?.jsonPrimitive?.content
                LootyRow(
                    buildAnnotatedString { withStyle(SpanStyle(fontWeight = if (unread) FontWeight.SemiBold else FontWeight.Normal)) { append(title.ifBlank { notificationText(n) }) } },
                    supporting = if (n.kind == "mail" && from != null) from else notificationText(n),
                    meta = relativeTime(n.created_at, ctx),
                    divider = index > 0,
                    leading = { Avatar(n.actor_name ?: from ?: "Looty", 32.dp) },
                    trailing = if (unread) ({ Box(Modifier.size(8.dp).clip(CircleShape).background(MaterialTheme.colorScheme.primary)) }) else null,
                    onClick = {
                        state.markRead(n)
                        // Tâche et mail : écrans natifs ; le reste (pages…) dans l'écran web.
                        val (kind, id) = n.target.split(":", limit = 2).let { it[0] to it.getOrElse(1) { "" } }
                        when (kind) {
                            "task" -> opener.task(id)
                            "mail" -> { if (id.isNotEmpty()) state.selectMailAccount(id); opener.route("mail") }
                            "announcement" -> opener.route("announcements")
                            else -> openWeb(ctx, Paths.notification(ws, n))
                        }
                    },
                )
            }
        }
    }
}
