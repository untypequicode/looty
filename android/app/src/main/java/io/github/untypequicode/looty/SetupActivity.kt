package io.github.untypequicode.looty

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import io.github.untypequicode.looty.ui.LootySurface
import io.github.untypequicode.looty.ui.LootyTheme
import io.github.untypequicode.looty.ui.displayCase
import io.github.untypequicode.looty.ui.monoStyle
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlin.concurrent.thread

/** Premier lancement (ou « Ajouter une instance ») : adresse du serveur Looty. */
class SetupActivity : ComponentActivity() {
    companion object {
        /** Instance d'où vient un lien reçu (adresse préremplie). */
        const val EXTRA_INSTANCE = "instance"
        /** Page /w/… de ce lien, ouverte une fois connecté à cette instance. */
        const val EXTRA_PATH = "path"
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val fromLink = intent.getStringExtra(EXTRA_INSTANCE)
        val current = fromLink ?: ""
        setContent {
            LootyTheme {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) { Setup(current, fromLink != null, ::done) }
            }
        }
    }

    private fun done(origin: String) {
        // Ajoute l'instance (ou retrouve celle qui existe) et l'active ; l'app repart d'un état neuf sur elle.
        Config.setServer(this, origin)
        val main = Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TASK or Intent.FLAG_ACTIVITY_NEW_TASK)
        // La page du lien, si l'on s'est bien connecté à son instance (pas à une autre adresse saisie).
        val path = intent.getStringExtra(EXTRA_PATH)
        val server = intent.getStringExtra(EXTRA_INSTANCE)
        if (path != null && server != null && InstanceLinks.origin(server) == InstanceLinks.origin(origin)) {
            main.data = android.net.Uri.parse(InstanceLinks.appLink(path))
        }
        startActivity(main)
        finish()
    }
}

@Composable
private fun Setup(initial: String, fromLink: Boolean, onDone: (String) -> Unit) {
    var url by remember { mutableStateOf(initial.removePrefix("https://")) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<Int?>(null) }

    fun submit() {
        val origin = Config.normalize(url)
        if (origin == null) { error = R.string.setup_not_looty; return }
        if (origin.startsWith("http://") && !Config.cleartextAllowed(origin)) { error = R.string.setup_https; return }
        busy = true
        error = null
        thread {
            var target = origin
            var h = Config.health(origin)
            // Sans « http(s):// » : un serveur local (réseau domestique) peut n'être qu'en http.
            val plain = origin.replaceFirst("https://", "http://")
            if (h == Config.Health.Unreachable && !url.contains("://") && Config.cleartextAllowed(plain)) {
                h = Config.health(plain)
                target = plain
            }
            android.os.Handler(android.os.Looper.getMainLooper()).post {
                busy = false
                when (h) {
                    is Config.Health.Ok -> onDone(target)
                    Config.Health.NotLooty -> error = R.string.setup_not_looty
                    Config.Health.Unreachable -> error = R.string.setup_unreachable
                }
            }
        }
    }

    Column(
        Modifier.fillMaxSize().systemBarsPadding().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 32.dp),
        verticalArrangement = Arrangement.Center,
    ) {
        // Porte d'entrée, comme la connexion du web : le logo et le nom, puis une carte calme, une seule action.
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(bottom = 28.dp)) {
            Image(painterResource(R.drawable.ic_logo_mark), contentDescription = null, modifier = Modifier.size(40.dp))
            Spacer(Modifier.width(12.dp))
            Text(displayCase(stringResource(R.string.share_label)), style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onSurface)
        }
        LootySurface(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(20.dp)) {
                Text(displayCase(stringResource(R.string.setup_title)), style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onSurface)
                Text(
                    stringResource(if (fromLink) R.string.setup_from_link else R.string.setup_hint),
                    style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 6.dp, bottom = 20.dp),
                )
                OutlinedTextField(
                    value = url,
                    onValueChange = { url = it; error = null },
                    label = { Text(stringResource(R.string.setup_url)) },
                    placeholder = { Text("looty.example.org") },
                    singleLine = true,
                    isError = error != null,
                    supportingText = error?.let { e -> { Text(stringResource(e)) } },
                    textStyle = monoStyle(MaterialTheme.typography.bodyLarge),
                    shape = MaterialTheme.shapes.medium,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go, autoCorrectEnabled = false),
                    keyboardActions = KeyboardActions(onGo = { if (!busy) submit() }),
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(16.dp))
                Button(onClick = ::submit, enabled = !busy && url.isNotBlank(), shape = MaterialTheme.shapes.medium, modifier = Modifier.fillMaxWidth().height(52.dp)) {
                    Text(stringResource(if (busy) R.string.setup_checking else R.string.setup_connect))
                }
            }
        }
    }
}
