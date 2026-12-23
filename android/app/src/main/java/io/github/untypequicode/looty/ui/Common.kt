package io.github.untypequicode.looty.ui

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.ArrowForward
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.WebActivity
import io.github.untypequicode.looty.api.Notification
import kotlinx.serialization.json.jsonPrimitive
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** Liens vers les écrans web de l'espace. */
object Paths {
    fun doc(ws: String, id: String) = "/w/$ws/doc/$id"
    fun task(ws: String, board: String, id: String) = "/w/$ws/board/$board?task=$id"
    fun board(ws: String, id: String) = "/w/$ws/board/$id"
    fun screen(ws: String, name: String) = "/w/$ws/$name"
    fun notification(ws: String, n: Notification): String {
        val (kind, id) = n.target.split(":", limit = 2).let { it[0] to it.getOrElse(1) { "" } }
        return when (kind) {
            "task" -> n.data["board_id"]?.jsonPrimitive?.content?.let { task(ws, it, id) } ?: "/w/$ws/task/$id"
            "page" -> doc(ws, id)
            "board" -> board(ws, id)
            "mail" -> "/w/$ws/mail?account=$id"
            "announcement" -> "/w/$ws/announcements"
            "update" -> "/w/$ws/settings/admin-status"
            else -> "/w/$ws/inbox"
        }
    }
}

fun openWeb(ctx: Context, path: String) = WebActivity.open(ctx, path)

/** Avatar : initiales sur une couleur stable par personne. */
@Composable
fun Avatar(name: String?, size: Dp = 32.dp) {
    val label = name?.trim()?.split(Regex("\\s+"))?.take(2)?.joinToString("") { it.take(1).uppercase() }?.ifEmpty { "?" } ?: "?"
    val hues = listOf(0xFF5E6AD2, 0xFF2A78D6, 0xFF1BAF7A, 0xFFEB6834, 0xFFE87BA4, 0xFF4A3AA7, 0xFFEDA100)
    val c = Color(hues[(name ?: "").hashCode().mod(hues.size)])
    Box(Modifier.size(size).clip(CircleShape).background(c), contentAlignment = Alignment.Center) {
        Text(label, color = Color.White, fontSize = (size.value * 0.38f).sp, fontWeight = FontWeight.SemiBold)
    }
}

/**
 * État vide dessiné : icône discrète, une phrase courte et, si besoin, l'action unique pour en sortir.
 * [action] et [onAction] vont ensemble (bouton tonal sous la phrase).
 */
@Composable
fun EmptyState(icon: ImageVector, text: String, modifier: Modifier = Modifier, action: String? = null, onAction: (() -> Unit)? = null) {
    Column(modifier.fillMaxWidth().padding(vertical = 48.dp, horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Icon(icon, null, Modifier.size(40.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(12.dp))
        Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyMedium)
        if (action != null && onAction != null) {
            Spacer(Modifier.height(16.dp))
            FilledTonalButton(onClick = onAction) { Text(action) }
        }
    }
}

/**
 * En-tête de section d'une liste (« En retard 1 ») : texte discret en semi-gras, [count] en mono, [action] quiet à droite.
 * Remplace [SectionTitle] ; à placer entre deux groupes de [LootyRow].
 */
@Composable
fun SectionHeader(text: String, modifier: Modifier = Modifier, count: Int? = null, action: (@Composable () -> Unit)? = null) {
    Row(modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 20.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (count != null) {
            Spacer(Modifier.width(8.dp))
            Text(count.toString(), style = monoStyle(MaterialTheme.typography.labelMedium), color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.weight(1f))
        action?.invoke()
    }
}

/** Ancien nom de [SectionHeader] (sans compteur), gardé pour les écrans pas encore refaits. */
@Composable
fun SectionTitle(text: String, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) =
    SectionHeader(text, modifier, null, action)

/**
 * Carte calme : fond de carte du thème, contour fin, rayon moyen, sans ombre portée. Ne jamais imbriquer deux cartes.
 * Avec [onClick] la carte entière est cliquable.
 */
@Composable
fun LootySurface(modifier: Modifier = Modifier, onClick: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    val colors = MaterialTheme.colorScheme
    val border = androidx.compose.foundation.BorderStroke(1.dp, colors.outlineVariant)
    if (onClick != null) Surface(onClick, modifier, shape = MaterialTheme.shapes.medium, color = colors.surfaceContainer, border = border) { Column(content = content) }
    else Surface(modifier, shape = MaterialTheme.shapes.medium, color = colors.surfaceContainer, border = border) { Column(content = content) }
}

/**
 * En-tête de panneau : icône en gris, titre au style display, lien discret à droite ([action] + [onAction], avec une flèche).
 * Se place en haut d'une [LootySurface], au-dessus des [LootyRow].
 */
@Composable
fun PanelHeader(icon: ImageVector, title: String, modifier: Modifier = Modifier, action: String? = null, onAction: (() -> Unit)? = null) {
    Row(modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 8.dp).heightIn(min = 40.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.width(10.dp))
        Text(title, style = MaterialTheme.typography.titleLarge.copy(fontSize = 16.sp), color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.weight(1f), maxLines = 1)
        if (action != null && onAction != null) TextButton(onClick = onAction, colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.onSurfaceVariant)) {
            Text(action, style = MaterialTheme.typography.labelLarge)
            Spacer(Modifier.width(4.dp))
            Icon(Icons.AutoMirrored.Outlined.ArrowForward, null, Modifier.size(14.dp))
        }
    }
}

/**
 * Ligne à filet fin : [leading] (case, icône, avatar), [title] et [supporting] au centre, [meta] à droite en mono
 * (heure, compteur, identifiant) puis [trailing]. [divider] trace le filet du haut (le mettre à false sur la première ligne d'un panneau).
 * Rembourrage 10 dp en hauteur, 16 dp sur les côtés.
 */
@Composable
fun LootyRow(
    title: String,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    supporting: String? = null,
    meta: String? = null,
    late: Boolean = false,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
    divider: Boolean = true,
) = LootyRow(androidx.compose.ui.text.AnnotatedString(title), modifier, onClick, supporting, meta, late, leading, trailing, divider)

/** Variante de [LootyRow] dont le titre porte des styles (nom en gras dans un fil d'activité, titre non lu…). */
@Composable
fun LootyRow(
    title: androidx.compose.ui.text.AnnotatedString,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    supporting: String? = null,
    meta: String? = null,
    late: Boolean = false,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
    divider: Boolean = true,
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
                Text(title, style = MaterialTheme.typography.bodyLarge, color = colors.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (supporting != null) Text(supporting, style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (meta != null) {
                Spacer(Modifier.width(12.dp))
                Text(meta, style = monoStyle(MaterialTheme.typography.labelMedium), color = if (late) colors.error else colors.onSurfaceVariant, fontWeight = if (late) FontWeight.SemiBold else null)
            }
            if (trailing != null) { Spacer(Modifier.width(8.dp)); trailing() }
        }
    }
}

/**
 * Pastille de filtre ou d'étiquette en forme de pilule. [selected] la remplit avec la couleur du thème ; sans [onClick] elle n'est qu'une étiquette.
 */
@Composable
fun LootyChip(label: String, modifier: Modifier = Modifier, selected: Boolean = false, onClick: (() -> Unit)? = null, icon: ImageVector? = null) {
    val colors = MaterialTheme.colorScheme
    FilterChip(
        selected = selected, onClick = onClick ?: {}, enabled = onClick != null || selected, modifier = modifier,
        label = { Text(label, style = MaterialTheme.typography.labelLarge, maxLines = 1) },
        leadingIcon = icon?.let { { Icon(it, null, Modifier.size(16.dp)) } },
        shape = androidx.compose.foundation.shape.CircleShape,
        colors = FilterChipDefaults.filterChipColors(
            selectedContainerColor = colors.onSurface, selectedLabelColor = colors.surface, selectedLeadingIconColor = colors.surface,
            labelColor = colors.onSurfaceVariant, iconColor = colors.onSurfaceVariant,
            disabledLabelColor = colors.onSurfaceVariant, disabledLeadingIconColor = colors.onSurfaceVariant,
        ),
        border = FilterChipDefaults.filterChipBorder(enabled = true, selected = selected, borderColor = colors.outlineVariant, selectedBorderColor = colors.onSurface,
            disabledBorderColor = colors.outlineVariant),
    )
}

/**
 * Barre supérieure d'un écran, comme le mock-up : fond de l'écran, grand titre au style display, actions en gris.
 * Sans [onBack] c'est la barre d'un onglet ; avec, une flèche de retour (écrans de détail).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LootyTopBar(title: String, modifier: Modifier = Modifier, onBack: (() -> Unit)? = null, actions: @Composable RowScope.() -> Unit = {}) {
    TopAppBar(
        title = { Text(displayCase(title), style = MaterialTheme.typography.headlineSmall, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        modifier = modifier,
        navigationIcon = { if (onBack != null) IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Outlined.ArrowBack, stringResource(R.string.back)) } },
        actions = actions,
        colors = lootyBarColors(),
    )
}

/**
 * Barre d'un écran de détail (tâche, message, document) : petite ligne de contexte discrète (« Tableau · Colonne ») au lieu
 * d'un grand titre, le vrai titre étant dans le contenu au style display.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LootyDetailBar(context: String, onBack: () -> Unit, modifier: Modifier = Modifier, actions: @Composable RowScope.() -> Unit = {}) {
    TopAppBar(
        title = { Text(context, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        modifier = modifier,
        navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Outlined.ArrowBack, stringResource(R.string.back)) } },
        actions = actions,
        colors = lootyBarColors(),
    )
}

/** Couleurs des barres supérieures : fond de l'écran (pas de teinte au défilement), icônes en gris. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun lootyBarColors(): TopAppBarColors {
    val colors = MaterialTheme.colorScheme
    return TopAppBarDefaults.topAppBarColors(
        containerColor = colors.background, scrolledContainerColor = colors.background, titleContentColor = colors.onSurface,
        navigationIconContentColor = colors.onSurfaceVariant, actionIconContentColor = colors.onSurfaceVariant,
    )
}

/** « il y a 5 min », « hier »… */
fun relativeTime(iso: String, ctx: Context): String {
    val t = runCatching { Instant.parse(iso) }.getOrNull() ?: return ""
    val d = Duration.between(t, Instant.now())
    val fr = ctx.resources.configuration.locales[0].language == "fr"
    return when {
        d.toMinutes() < 1 -> if (fr) "à l’instant" else "just now"
        d.toMinutes() < 60 -> if (fr) "il y a ${d.toMinutes()} min" else "${d.toMinutes()} min ago"
        d.toHours() < 24 -> if (fr) "il y a ${d.toHours()} h" else "${d.toHours()} h ago"
        d.toDays() < 7 -> if (fr) "il y a ${d.toDays()} j" else "${d.toDays()} d ago"
        else -> t.atZone(ZoneId.systemDefault()).toLocalDate().format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM))
    }
}

fun localDate(iso: String?): LocalDate? = iso?.let { runCatching { Instant.parse(it).atZone(ZoneId.systemDefault()).toLocalDate() }.getOrNull() }

@Composable
fun dayLabel(d: LocalDate): String = when (d) {
    LocalDate.now() -> stringResource(R.string.today)
    LocalDate.now().plusDays(1) -> stringResource(R.string.tomorrow)
    else -> d.format(DateTimeFormatter.ofPattern("d MMM"))
}

@Composable
fun notificationText(n: Notification): String {
    val who = n.actor_name ?: "?"
    return when (n.kind) {
        "mention" -> stringResource(R.string.n_mention, who)
        "assigned" -> stringResource(R.string.n_assigned, who)
        "comment" -> stringResource(R.string.n_comment, who)
        "due_soon" -> stringResource(R.string.n_due_soon)
        "completed" -> stringResource(R.string.n_completed, who)
        "mail" -> stringResource(R.string.n_mail)
        "announcement" -> stringResource(R.string.n_announcement, who)
        "app_update" -> stringResource(R.string.update_available_title)
        else -> stringResource(R.string.n_other)
    }
}

/**
 * À appeler dans le contenu d'une feuille modale : sa fenêtre de dialogue ajoute sinon un
 * voile clair sur la barre de navigation par gestes (comme l'activité, qui le désactive).
 */
@Composable
fun NoNavScrim() {
    val view = androidx.compose.ui.platform.LocalView.current
    androidx.compose.runtime.LaunchedEffect(view) {
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            val provider = (view.parent as? androidx.compose.ui.window.DialogWindowProvider) ?: (view as? androidx.compose.ui.window.DialogWindowProvider)
            provider?.window?.isNavigationBarContrastEnforced = false
        }
    }
}

/** Lignes de liste dans une feuille modale : fond de la feuille, pas celui de l'écran. */
@Composable
fun sheetItemColors() = ListItemDefaults.colors(containerColor = Color.Transparent)

/** Code d'erreur du serveur → phrase pour l'utilisateur (les codes inconnus donnent un message général). */
fun errorText(ctx: Context, code: String?): String {
    val c = code.orEmpty().substringBefore(':').trim()
    val res = when (c) {
        "forbidden", "http_403" -> R.string.error_forbidden
        "offline" -> R.string.error_offline
        "study_nothing_to_score" -> R.string.err_study_nothing_to_score
        "mail_unreachable" -> R.string.err_mail_unreachable
        "mail_private_address" -> R.string.err_mail_private_address
        "mail_tls_failed" -> R.string.err_mail_tls_failed
        "mail_starttls_failed" -> R.string.err_mail_starttls_failed
        "mail_auth_failed" -> R.string.err_mail_auth_failed
        "mail_timeout" -> R.string.err_mail_timeout
        "mail_imap_error" -> R.string.err_mail_imap_error
        "mail_secret_unreadable" -> R.string.err_mail_secret_unreadable
        "mail_invalid_host" -> R.string.err_mail_invalid_host
        "mail_invalid_webmail" -> R.string.err_mail_invalid_webmail
        "mail_too_many" -> R.string.err_mail_too_many
        "mail_unreadable" -> R.string.err_mail_unreadable
        "mail_smtp_auth_failed" -> R.string.err_mail_smtp_auth_failed
        "mail_smtp_unreachable" -> R.string.err_mail_smtp_unreachable
        "mail_smtp_error" -> R.string.err_mail_smtp_error
        "mail_no_smtp" -> R.string.err_mail_no_smtp
        "mail_no_recipient" -> R.string.err_mail_no_recipient
        "mail_too_many_recipients" -> R.string.err_mail_too_many_recipients
        "mail_invalid_address" -> R.string.err_mail_invalid_address
        "mail_invalid_from" -> R.string.err_mail_invalid_from
        "mail_too_large" -> R.string.err_mail_too_large
        "mail_invalid_attachment" -> R.string.err_mail_invalid_attachment
        "mail_invalid_message" -> R.string.err_mail_invalid_message
        "mail_invalid_folder" -> R.string.err_mail_invalid_folder
        "mail_folder_failed" -> R.string.err_mail_folder_failed
        "mail_move_failed" -> R.string.err_mail_move_failed
        "moodle_invalid_url" -> R.string.err_moodle_invalid_url
        "moodle_unreachable" -> R.string.err_moodle_unreachable
        "moodle_not_moodle" -> R.string.err_moodle_not_moodle
        "moodle_ws_disabled" -> R.string.err_moodle_ws_disabled
        "moodle_auth_failed" -> R.string.err_moodle_auth_failed
        "moodle_invalid_token" -> R.string.err_moodle_invalid_token
        "moodle_not_connected" -> R.string.err_moodle_not_connected
        "moodle_bad_response" -> R.string.err_moodle_bad_response
        "moodle_error" -> R.string.err_moodle_error
        "moodle_http_error" -> R.string.err_moodle_http_error
        "moodle_no_calendar_export" -> R.string.err_moodle_no_calendar_export
        "moodle_timeout" -> R.string.err_moodle_timeout
        "caldav_invalid_url" -> R.string.err_caldav_invalid_url
        "caldav_https_required" -> R.string.err_caldav_https_required
        "caldav_private_address" -> R.string.err_caldav_private_address
        "caldav_unreachable" -> R.string.err_caldav_unreachable
        "caldav_auth_failed" -> R.string.err_caldav_auth_failed
        "caldav_bad_xml" -> R.string.err_caldav_bad_xml
        "caldav_no_principal" -> R.string.err_caldav_no_principal
        "caldav_no_calendar_home" -> R.string.err_caldav_no_calendar_home
        "caldav_too_many_redirects" -> R.string.err_caldav_too_many_redirects
        "caldav_secret_unreadable" -> R.string.err_caldav_secret_unreadable
        "caldav_too_many" -> R.string.err_caldav_too_many
        "caldav_unexpected_status" -> R.string.err_caldav_unexpected_status
        "caldav_put_failed" -> R.string.err_caldav_put_failed
        else -> R.string.error_generic
    }
    val detail = code.orEmpty().substringAfter(':', "").trim()
    return ctx.getString(res) + if (c == "mail_invalid_address" && detail.isNotEmpty()) " : $detail" else ""
}

/** Titre au style display : Départs l'écrit en capitales comme ses panneaux (le web le fait par `text-transform`). */
fun displayCase(title: String): String =
    if (AppTheme.look == "departs" && !(AppTheme.phoneColors && android.os.Build.VERSION.SDK_INT >= 31)) title.uppercase() else title

/** Grand titre d'écran au style display, avec sa méta discrète en dessous (« Bonjour, Léa » puis la date). */
@Composable
fun PageHeading(title: String, modifier: Modifier = Modifier, meta: String? = null) {
    Column(modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 12.dp)) {
        Text(displayCase(title), style = MaterialTheme.typography.headlineMedium, color = MaterialTheme.colorScheme.onSurface)
        if (meta != null) Text(meta, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
    }
}

/** Phrase d'un panneau vide (« Rien de prévu aujourd'hui »), comme `.sempty` du web ; se place sous un [PanelHeader]. */
@Composable
fun PanelEmpty(text: String, modifier: Modifier = Modifier) {
    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
    Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 14.dp))
}

/** Lignes fantômes du premier chargement (`.skeleton` du web) : barres calmes à la couleur de survol du thème. */
@Composable
fun SkeletonRows(count: Int = 4, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme.surfaceVariant
    Column(modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        repeat(count) { i ->
            Row(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(18.dp).clip(CircleShape).background(c))
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Box(Modifier.fillMaxWidth(if (i % 2 == 0) 0.7f else 0.5f).height(12.dp).clip(MaterialTheme.shapes.extraSmall).background(c))
                    Spacer(Modifier.height(6.dp))
                    Box(Modifier.fillMaxWidth(0.3f).height(10.dp).clip(MaterialTheme.shapes.extraSmall).background(c))
                }
            }
        }
    }
}

/**
 * Réglage à interrupteur : libellé (et texte d'aide) à gauche, [Switch] à droite ; toute la ligne bascule.
 * [divider] trace le filet du haut, comme [LootyRow].
 */
@Composable
fun SwitchRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier, supporting: String? = null, enabled: Boolean = true, divider: Boolean = false) {
    val colors = MaterialTheme.colorScheme
    Column(modifier) {
        if (divider) HorizontalDivider(color = colors.outlineVariant)
        Row(
            Modifier.fillMaxWidth().clickable(enabled = enabled) { onChange(!checked) }.padding(horizontal = 20.dp, vertical = 10.dp).heightIn(min = 40.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(label, style = MaterialTheme.typography.bodyLarge, color = if (enabled) colors.onSurface else colors.onSurfaceVariant)
                if (supporting != null) Text(supporting, style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
            }
            Spacer(Modifier.width(16.dp))
            Switch(checked = checked, onCheckedChange = onChange, enabled = enabled)
        }
    }
}

/** Petit intitulé de groupe dans une feuille ou un formulaire (« Étiquettes », « Personnes ») : discret, jamais coloré. */
@Composable
fun SheetLabel(text: String, modifier: Modifier = Modifier) {
    Text(text, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = modifier.padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 8.dp))
}

/** Heure locale « 17:00 » d'un instant ISO (vide s'il est illisible). */
fun hhmm(iso: String?): String = iso?.let { runCatching { Instant.parse(it).atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("HH:mm")) }.getOrNull() }.orEmpty()

/** Message d'erreur d'une exception (code du serveur, ou serveur injoignable). */
fun errorText(ctx: Context, e: Throwable?): String =
    errorText(ctx, (e as? io.github.untypequicode.looty.api.ApiException)?.code ?: "offline")
