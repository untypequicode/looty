---
title: "E-mails, push, Moodle, Jupyter et stockage"
seoTitle: "Services Looty : SMTP, push, Moodle, Jupyter, stockage"
description: "Configurer les services facultatifs de Looty : e-mails SMTP, notifications push (Web Push, UnifiedPush), Moodle, serveurs Jupyter et stockage des fichiers."
---

## E-mails (SMTP)

À configurer dans *Administration > Services et stockage > E-mail* (recommandé), ou par variables en repli : `SMTP_HOST`, `SMTP_FROM` (les deux pour l’activer), `SMTP_PORT`, `SMTP_SECURITY` (`starttls`, `tls`, `none`), `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM_NAME`. Les fichiers compose les transmettent depuis `.env`.

## Tâches par mail (IMAP)

Les membres peuvent écrire à une boîte réservée à Looty et retrouver une tâche (voir [Mail](/fr/docs/use/features/mail/)). Configurez-la dans *Administration > Services et stockage > E-mail* :

Configurez d’abord l’[envoi d’e-mails](#e-mails-smtp) : c’est ce compte qui envoie le message d’essai, et les liens qui confirment les autres adresses des membres.

1. Créez une boîte qui ne sert qu’à cela, par exemple `looty@example.com`. Votre fournisseur doit y livrer les adresses en « + » (`looty+site@example.com`).
2. Saisissez son adresse et son mot de passe, vérifiez le serveur proposé, puis choisissez **Connecter et tester**. Looty crée un dossier `Looty-processed` et envoie un message d’essai à une adresse en « + » de cette boîte. S’il ne part pas, rien n’est enregistré et l’erreur s’affiche.
3. La fonction s’active quand ce message arrive, en général en moins d’une minute.
4. Donnez l’adresse de Looty aux membres. Ils la trouvent aussi dans la page Mail.

| Fournisseur | À savoir |
|---|---|
| Gmail, Google Workspace | Il faut un [mot de passe d’application](https://support.google.com/accounts/answer/185833), donc la validation en deux étapes. |
| iCloud, Fastmail | Il faut un mot de passe d’application. |
| Outlook.com, Microsoft 365 | Ne fonctionne pas : Microsoft n’accepte plus l’IMAP avec un mot de passe. |
| Autre | Demandez si les adresses en « + » (*subaddressing*) sont livrées. |

Looty lit les messages arrivés après la configuration et ne touche pas aux plus anciens. Les messages traités vont dans le dossier `Looty-processed` et sont supprimés après 30 jours (15 à 365). Seuls les membres sont reconnus. Les autres expéditeurs sont ignorés sans réponse, et les 30 derniers refus sont listés sur la même page.

Pour vérifier l’auteur d’un message, le serveur consulte les clés DKIM : il lui faut un accès DNS sortant. Une boîte sur un réseau privé demande `CALDAV_ALLOW_PRIVATE=true`.

### Si ça ne marche pas

- **Le message d’essai n’arrive pas** : cherchez-le dans les indésirables et déplacez-le vers la boîte de réception. S’il n’est nulle part, le fournisseur ne livre pas les adresses en « + ».
- **« Looty ne peut pas lire la boîte »** : le mot de passe a sans doute changé. Saisissez le nouveau dans *Connexion à la boîte*. Les mails arrivés pendant la panne seront traités.
- **Le mail d’un membre est refusé** : la liste *Mails sans suite* donne la raison. Le plus souvent, le membre a écrit depuis une adresse qui n’est pas confirmée sur son compte. Avec une connexion OIDC, l’adresse est reconnue à la connexion suivante si le fournisseur la déclare vérifiée (`email_verified`) ; sinon, le membre la confirme par un lien.
- **Un mail est dans `Looty-processed` mais aucune tâche n’apparaît** : Looty l’a lu et a pris une décision. S’il n’est pas dans *Mails sans suite*, il attend la confirmation de son auteur dans sa boîte de réception Looty, ou la tâche est dans son tableau par défaut.
- **Vous testez avec la boîte de Looty elle-même** : écrivez depuis l’adresse d’un membre, pas depuis cette boîte.

## Notifications push

- **Web Push** (navigateurs et web app iPhone) fonctionne sans réglage : Looty crée sa propre clé VAPID au premier besoin et la stocke chiffrée. L’instance doit être servie en HTTPS et pouvoir joindre les services push des navigateurs.
- **UnifiedPush** (Android) : les gens installent un distributeur UnifiedPush (par exemple ntfy) sur leur téléphone et le choisissent dans l’app. Vous pouvez héberger votre propre distributeur ; rien à régler dans Looty.

## Moodle

Chaque personne relie son propre compte Moodle depuis ses paramètres ; rien n’est requis sur l’instance. Réglages facultatifs : `MOODLE_POLL_SECONDS`, `MOODLE_CACHE_MB`, `MOODLE_CACHE_FILE_MB` (non transmis par les fichiers compose : ajoutez-les dans un `docker-compose.override.yml`).

## Jupyter

Les serveurs Jupyter des projets ne sont contactés que par le serveur Looty. Par défaut, les serveurs en réseau privé ou en `http` sont refusés : mettez `JUPYTER_ALLOW_PRIVATE=true` si votre serveur Jupyter tourne sur votre réseau local ou sur le même hôte. Pour que chacun utilise son propre ordinateur comme serveur Jupyter sans ouvrir de port, voir [Tunnels PC](/fr/docs/host/operate/tunnels/).

## CalDAV et fournisseurs d’IA

Les serveurs CalDAV externes en réseau privé demandent `CALDAV_ALLOW_PRIVATE=true` ; les fournisseurs d’IA en réseau privé (par exemple Ollama) demandent `AI_ALLOW_PRIVATE=true`.

## Stockages externes

Les [stockages externes](/fr/docs/use/features/external-storage/) (Nextcloud, NAS…) marchent sans réglage quand leur adresse est publique et en `https://`. Un serveur en réseau privé ou en `http` est refusé, sauf si vous l’autorisez dans `.env` :

```sh
# .env
STORAGE_ALLOW_PRIVATE=true
```

Si vous avez installé Looty avant la 0.132.0, ajoutez aussi cette ligne à `docker-compose.yml`, sous `backend` > `environment`, exactement comme écrite : la valeur, elle, reste dans `.env` ([pourquoi](/fr/docs/host/operate/updates/#nouvelles-variables)).

```yaml
# docker-compose.yml
      STORAGE_ALLOW_PRIVATE: ${STORAGE_ALLOW_PRIVATE:-false}
```

Lancez ensuite `docker compose up -d`. Toutes les personnes de l’instance pourront alors faire contacter à votre serveur des machines de votre réseau.

## Google Drive

Permet de joindre des fichiers de Google Drive aux pages et aux tâches. Google Drive reste masqué tant qu’un client, gratuit, n’est pas défini dans la console Google Cloud. *Administration > Instance > Google Drive* montre ce qui manque, et l’adresse de redirection exacte à copier.

Il faut une adresse publique en `https://` avec un nom de domaine : Google refuse les adresses IP et le http simple, sauf pour `localhost`.

1. **Projet.** Dans la [console Google Cloud](https://console.cloud.google.com/), créez un projet, ou ouvrez celui de la [connexion avec Google](/fr/docs/host/sign-in/google/).
2. **API.** Activez [Google Drive API](https://console.cloud.google.com/apis/library/drive.googleapis.com) et [Google Picker API](https://console.cloud.google.com/apis/library/picker.googleapis.com) dans ce projet.
3. **Écran de consentement.** Ouvrez [Google Auth platform](https://console.cloud.google.com/auth/overview). S’il n’est pas encore configuré, sélectionnez **Commencer**, puis indiquez un nom (affiché aux personnes), votre e-mail et l’audience : *Interne* si tout le monde fait partie de votre Google Workspace, *Externe* sinon.
4. **Permission.** Dans *Accès aux données*, ajoutez la permission `https://www.googleapis.com/auth/drive.file`. Looty n’en demande pas d’autre : il n’atteint que les fichiers choisis, donc Google n’exige pas son audit de sécurité.
5. **Personnes.** Avec une audience *Externe*, l’application commence en mode *Test* : dans *Audience*, ajoutez chaque personne comme utilisateur test, ou publiez l’application pour l’ouvrir à tout le monde. La limite de 7 jours du mode test ne gêne pas ici, car Looty ne garde aucun accès à Google.
6. **Client.** Dans *Clients*, créez un client de type **Application Web**. Dans *URI de redirection autorisés*, collez l’adresse affichée par Looty : `https://looty.example.org/google-drive`, avec votre domaine. Laissez vides les origines JavaScript.
7. **Secret.** Copiez l’identifiant et le secret du client dès sa création : **Google n’affiche le secret qu’une fois**. Si vous l’avez perdu, ou si vous réutilisez le client de la connexion Google sans avoir gardé son secret, ouvrez le client et ajoutez un nouveau secret.
8. **Looty.** Ajoutez les deux valeurs à `.env`, puis lancez `docker compose up -d` :

```sh
# .env
GOOGLE_DRIVE_CLIENT_ID=<id>.apps.googleusercontent.com
GOOGLE_DRIVE_CLIENT_SECRET=<secret>
```

Si vous avez installé Looty avant la 0.132.0, ajoutez aussi ces lignes à `docker-compose.yml`, sous `backend` > `environment`, exactement comme écrites : les valeurs, elles, restent dans `.env` ([pourquoi](/fr/docs/host/operate/updates/#nouvelles-variables)).

```yaml
# docker-compose.yml
      GOOGLE_DRIVE_CLIENT_ID: ${GOOGLE_DRIVE_CLIENT_ID:-}
      GOOGLE_DRIVE_CLIENT_SECRET: ${GOOGLE_DRIVE_CLIENT_SECRET:-}
```

9. **Vérification.** *Administration > Instance > Google Drive* demande à Google s’il accepte le client. Looty ne peut vérifier ni l’adresse de redirection ni les API : joignez un fichier de Google Drive à une page pour en être sûr.

| Ce que vous voyez | Ce qu’il faut faire |
|---|---|
| Looty : pas encore activé, ou une variable manque, alors que `.env` est rempli | Les variables n’arrivent pas au conteneur : ajoutez les lignes ci-dessus à `docker-compose.yml`, puis lancez `docker compose up -d`. `docker compose restart` ne suffit pas. |
| Looty : Google refuse le client | L’identifiant ou le secret est faux, ou le client a été supprimé. Copiez-les de nouveau, sans espace. |
| Google : `redirect_uri_mismatch` | L’adresse de redirection du client n’est pas exactement celle affichée par Looty. Un changement peut mettre quelques minutes à s’appliquer. |
| Google : `access_denied` | L’application est en mode test et cette personne n’est pas utilisateur test, ou elle est interne et la personne n’est pas dans votre Google Workspace. |
| Les fichiers sont choisis, mais Looty indique que le stockage refuse l’accès | Google Drive API n’est pas activée dans le projet du client. |

## Stockage des fichiers

Les fichiers envoyés sont dans `./backend/uploads` et les sauvegardes dans `./backend/backups`, à côté du fichier compose (montés dans le backend). Les données PostgreSQL sont dans `./data/postgres` (`LOOTY_DB_DATA` les déplace). Incluez-les toutes dans vos sauvegardes. LaTeX demande un compilateur dans l’image backend ou dans `LATEX_BIN_DIR`.
