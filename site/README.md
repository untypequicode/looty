# Site de Looty

Le site public du projet : page de présentation (français et anglais), **téléchargements** des applications,
métadonnées de **mise à jour** que lisent les applications, et **dépôt apt** signé pour Debian et Ubuntu.
**Facultatif** : le dépôt est public, GitHub suffit pour distribuer les applications (voir `RELEASING.md`). Ce site
sert à avoir une belle page de présentation, des adresses de téléchargement stables et votre propre dépôt apt, sans
dépendre de GitHub : les fichiers publiés y sont déposés par l'intégration continue.

Deux morceaux, tous deux très légers :

| Dossier | Rôle |
|---|---|
| `web/` | Pages statiques, [Astro](https://astro.build) (aucune bibliothèque dans le navigateur ; ~40 Ko au total). |
| `server/` | Serveur Rust (axum), un seul fil, ~5 Mo de mémoire. Sert les pages et les fichiers, fabrique `/latest.json` et les liens stables, reçoit les dépôts de l'intégration continue. |

## Adresses

| URL | Contenu |
|---|---|
| `/`, `/fr/` | Présentation, téléchargements |
| `/features/`, `/fr/features/` | Fonctionnalités, domaine par domaine (tableaux, mes tâches, documents, agenda, mail, projets, équipes, hors ligne) |
| `/roadmap/`, `/fr/roadmap/` | Feuille de route : contributeurs, à venir, versions par mois. Versions et contributeurs : `backend/releases.json`. « À venir » : issues ouvertes portant le label `roadmap`, avec leurs textes FR et EN dans `web/src/data/roadmap.json` (sans texte, le titre de l'issue s'affiche). `GH_TOKEN=… node web/scripts/github-data.mjs` prend les issues et les photos avant la construction ; le visiteur n'appelle jamais GitHub. |
| `/themes/`, `/fr/themes/`, `/themes/<id>/`, `/fr/themes/<id>/` | Galerie des dix thèmes (aperçus HTML vivants) et une page par thème, entièrement dans ce thème ; voir « Thèmes du site » |
| `/site-theme.js` | Thème et accent par défaut du site (`SITE_DEFAULT_THEME`, `SITE_DEFAULT_ACCENT`), lu par l'en-tête de chaque page avant l'affichage |
| `/install/`, `/fr/install/` | Générateur de configuration (zip Docker Compose ou NixOS, commande `install.sh`), dans le navigateur, sans appel au serveur (`docs/adr/0005-install-generator-runs-in-the-browser.md`). Il embarque `deploy/templates/` et `deploy/generate.mjs` : l'image se construit donc depuis la racine du dépôt (`docker build -f site/Dockerfile .`). `node scripts/check-seo.mjs` (dans `web/`, après `npm run build`) vérifie titre, description, canonical, hreflang, Open Graph, JSON-LD et plan du site de chaque page. |
| `/cli.sh`, `/cli.ps1` | Installation de la ligne de commande en une ligne (Linux et macOS, Windows). Les programmes viennent de GitHub ; version lue dans la publication `cli-latest` (`docs/adr/0038-command-line-client.md`) |
| `/privacy/`, `/fr/privacy/` | Politique de confidentialité (`web/src/content/docs/privacy.md` et `fr/privacy.md`). Adresse stable : c'est le `PrivacyUrl` du manifeste winget. À tenir à jour quand une application ou le serveur garde ou envoie de nouvelles données. |
| `/docs/`, `/fr/docs/` | Documentation (Starlight : recherche Pagefind, mode sombre) |
| `/sitemap.xml`, `/robots.txt` | Plan du site (accueil, générateur, documentation, deux langues, `lastmod`) et règles pour les robots |
| `/latest.json` | Dernières versions de `android`, `linux` et `windows` : version, date, titre, notes, somme SHA-256, taille, adresse du fichier. Lu par l'application Android. |
| `/download/android`, `/download/linux`, `/download/windows` | Liens stables : redirigent vers le dernier fichier |
| `/releases/<plateforme>/…` | Les fichiers (APK, .deb, installateur Windows), avec reprise de téléchargement |
| `/apt/…` | Dépôt apt signé (`stable main`) |
| `/fdroid/repo/…`, `/fdroid/fingerprint.txt` | Dépôt F-Droid de Looty (APK sans mise à jour intégrée, index signé) et empreinte de sa clé ; voir `docs/adr/0016-android-fdroid-variant-and-repository.md` |
| `PUT/DELETE /_upload/<chemin>`, `GET /_ls/<dossier>` | Dépôt de fichiers par l'intégration continue, avec le jeton (`Authorization: Bearer …`). Seuls les dossiers `releases/`, `apt/` et `fdroid/` sont acceptés. Désactivé si `UPLOAD_TOKEN` n'est pas défini. |

## Installer le site (Traefik)

1. **Sur le serveur du site**, avec `site/docker-compose.prod.yml` et un `.env` (modèle : `site/.env.example`) :
   ```
   SITE_DOMAIN=looty.untypequicode.fr
   SITE_UPLOAD_TOKEN=<openssl rand -hex 32>
   ```
   Les étiquettes Traefik sont celles de `docker-compose.prod.yml` (routeur `Host(\`${SITE_DOMAIN}\`)`, port 8080) : si votre
   Traefik utilise un réseau externe, des points d'entrée ou un résolveur de certificats précis, ajoutez les mêmes
   étiquettes/réseaux que ceux de votre déploiement de Looty. Le DNS de `looty.untypequicode.fr` doit pointer vers ce serveur.
2. **Publier l'image** (une fois) : GitHub → Actions → **Site** → *Run workflow*, ou un tag `site-v0.1.0`. Rendre le paquet
   `looty-site` public dans les réglages des paquets. Puis `docker compose -f docker-compose.prod.yml up -d`.
3. **Dans le dépôt GitHub** (Settings → Secrets and variables → Actions) :
   - onglet **Variables** → `SITE_URL` = `https://looty.untypequicode.fr`
   - onglet **Secrets** → `SITE_UPLOAD_TOKEN` = le même jeton que sur le serveur
   (ou : `gh variable set SITE_URL --body https://looty.untypequicode.fr` et `gh secret set SITE_UPLOAD_TOKEN`).
4. L'adresse est aussi dans `backend/releases.json` (champ **`"site"`**) : les serveurs Looty la donnent à leurs applications
   (`/api/releases`), qui savent ainsi où chercher les mises à jour ; un serveur peut la changer avec `LOOTY_SITE_URL`.
   Si le site est injoignable ou vide, l'application Android se rabat sur la publication GitHub.

Chaque version publiée par le workflow **Release** (Android signé, `.deb`, installateur Windows, dépôt apt) est déposée ici ;
les anciens fichiers sont retirés. Sans `SITE_URL`/`SITE_UPLOAD_TOKEN`, ces étapes sont ignorées.
Un gros fichier déposé à travers Traefik doit tenir dans son délai de lecture (60 s par défaut avec Traefik 3) : en cas
d'échec, augmenter `respondingTimeouts.readTimeout` du point d'entrée.

**Dépôt apt** : `desktop/scripts/apt-key.sh` crée la clé de signature (clé publique à commiter, clé privée dans le secret
`APT_GPG_PRIVATE_KEY`). Voir `desktop/README.md`.

## Développer

```sh
cd server && cargo test                         # tests du serveur
cd web && npm install && npm run dev            # pages avec rechargement
cd web && npm run build                         # → web/dist
WEB_DIR=web/dist DATA_DIR=/tmp/site UPLOAD_TOKEN=secret PORT=8080 server/target/debug/looty-site
```

Documentation : les pages sont dans `web/src/content/docs/docs/` (anglais) et `web/src/content/docs/fr/docs/` (français), au format Markdown ; chaque page existe dans les deux langues. Le build vérifie les liens internes (`starlight-links-validator`). La page `reference/environment` est **générée** : sources dans `docs/env-vars.json`, commande `node scripts/env-reference.mjs --write` (la CI échoue avec `--check` si une variable du code n'y figure pas).

Captures, mini-vidéos et aperçus (#155, #156, #157) : ils se refont sur une pile de développement complète (Postgres, backend avec
`LOOTY_DEV_LOGIN=true`, collaboration, interface ; voir la tâche `e2e` de `.github/workflows/ci.yml` ou `e2e/README.md`), avec le jeu de
données « Looty Démo » que `backend seed-demo` régénère à chaque lancement. Les scripts ont besoin de `playwright-core` (le plus simple :
`ln -s ../e2e/node_modules site/node_modules` après `npm ci` dans `e2e/`), de Chromium (`CHROMIUM=…` ; sous Nix : `nix-shell -p chromium ffmpeg`) et,
pour les vidéos, de `ffmpeg`.

```sh
export LOOTY=http://127.0.0.1:3000 DATABASE_URL=postgres://… CHROMIUM=…
node tools/screenshots.mjs [dossier] [en,fr] [dark,light] [écran…]   # public/shots/*.webp : accueil, tableau, document, agenda, annonces, notebook, recherche
node tools/videos.mjs [dossier] [en,fr] [dark,light] [scénario…]     # public/clips/*.{webm,mp4,webp}
node tools/og.mjs                                                    # public/og-en.png, og-fr.png (aperçus des réseaux sociaux)
```

Une seule commande refait donc tout : le workflow manuel **Site media** (`.github/workflows/site-media.yml`, *Run workflow*) monte la pile,
lance les deux scripts et dépose `shots/` et `clips/` comme artefacts.

Les captures `phone-*` viennent de l'application Android native (émulateur) et ne sont pas refaites par ces scripts.

Mini-vidéos : `tools/videos.mjs` enregistre des scénarios Playwright (curseur visible, mouvements fluides, un second navigateur pour les
scénarios à deux personnes, faux micro pour l'appel), coupe le chargement, puis `ffmpeg` les encode en WebM VP9, MP4 H.264 (repli) et
affiche WebP. **Budget : 600 Ko par fichier vidéo** (`BUDGET_KB`) : l'encodage baisse la qualité puis la taille jusqu'à y tenir. Scénarios :
`board` (tâche glissée), `search` (#mot-clé), `latex`, `calendar`, `collab` (deux curseurs), `poll`, `notebook` (Pyodide), `webr` (R dans le navigateur),
`call` (appel vocal avec faux micro) ; restent : application Android hors ligne puis synchro (demande un émulateur). `DRY_RUN=1` liste les fichiers attendus.
Seuls les WebM et affiches du thème **sombre** (français et anglais) sont versionnés dans `public/clips/` ; les MP4 et le thème clair sortent en
artefact du workflow. Le composant `src/components/Clip.astro` les affiche sur l'accueil (« Voyez-le à l'œuvre ») et dans la documentation
(pages `.mdx` de `use/features/`) : lecture à l'entrée dans l'écran, rien de téléchargé avant (`preload="none"`), affiche seule avec bouton
lecture si le mouvement est réduit, et rien de rendu quand les fichiers manquent.

Variables du serveur : `PORT` (8080), `WEB_DIR`, `DATA_DIR`, `UPLOAD_TOKEN`, `SITE_URL` (adresse publique ; sinon
déduite de l'en-tête `Host` / `X-Forwarded-*`), `SITE_DEFAULT_THEME` (thème du site pour qui n'a rien choisi, `nocturne` par défaut) et
`SITE_DEFAULT_ACCENT` (couleur d'accent, `indigo` par défaut). Ces deux dernières sont lues au démarrage, **sans reconstruire les pages** : voir ci-dessous.
Suivi d'audience [Umami](https://umami.is) facultatif, aussi sans reconstruction : `UMAMI_SCRIPT_URL` (adresse du script, en https) et
`UMAMI_WEBSITE_ID` (identifiant du site) vont ensemble, sinon rien n'est suivi ; `UMAMI_HOST_URL` (adresse de collecte, si elle diffère de celle du
script) et `UMAMI_DOMAINS` (domaines suivis, séparés par des virgules ; par défaut l'hôte de `SITE_URL`). Le script est chargé par `/site-theme.js`
(« Do Not Track » respecté) et la CSP autorise alors son origine. Une valeur invalide est signalée dans le journal et désactive le suivi.

## Thèmes du site

Le site porte les mêmes thèmes que l'application (nocturne, sumi, grille, metro, cocon, riso, surligneur, departs, tampon, graphite),
en clair et en sombre, avec les mêmes jetons (`--bg`, `--text`, `--accent`, `--font`, `--font-display`…) : toute la feuille de style du
site s'en sert, donc tout le site change avec le thème.

- **Une seule source** : `web/src/themeCss.ts` lit, à la construction, `frontend/app/assets/css/tokens.css`, `themes.css` et `themes/<id>.css`
  et n'en garde que les blocs de jetons (pas les règles des écrans de l'application, qui entreraient en collision avec les classes du
  site). Rien n'est copié à la main ; l'image se construit depuis la racine du dépôt (`site/Dockerfile` copie `frontend/app/assets/css/`).
  Les sélecteurs de l'application ne visent que `<html>` : les aperçus de la galerie reprennent donc les mêmes jetons sur un conteneur `.pv[data-pv="<id>"]`.
- **Polices** : paquets `@fontsource` (aucun CDN), déclarées pour tous les thèmes dans `web/src/styles/fonts.ts` (imports statiques) ; le navigateur ne télécharge un fichier que si le thème affiché utilise la famille ;
- **Choix du visiteur** : menu « Thème » de l'en-tête (dix thèmes, clair, sombre, système), enregistré dans `localStorage` (`looty-site-appearance`)
  et appliqué avant le premier affichage sur `<html data-look data-accent>` et la classe `light`. Les pages `/themes/<id>/` portent leur thème quel que soit ce choix.
- **Défaut du serveur** : `/site-theme.js` (une ligne : `window.LOOTY_SITE={theme:…,accent:…}`) est fabriqué par `site/server` d'après
  `SITE_DEFAULT_THEME` et `SITE_DEFAULT_ACCENT` ; le script de l'en-tête le lit avant la peinture, donc pas de flash et pas de nouvelle construction.
  Valeurs possibles : thèmes ci-dessus ; accents `theme` (couleur du thème), `indigo`, `orange`, `bleu`, `vert`, `jaune`, `noir`.
  Une valeur inconnue est signalée dans le journal et remplacée par la valeur intégrée, jamais une erreur. Un visiteur qui choisit un thème
  garde ce choix (avec la couleur du thème) ; sans choix, il voit le défaut du serveur.
