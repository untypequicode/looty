# Référencement du site de Looty

Ce que le site fait déjà tout seul, puis ce qui reste à faire à la main (comptes, DNS, contenus).

## Déjà en place (dans le code)

| Domaine | Ce qui est fait | Où |
|---|---|---|
| Balises | `<title>` 25–65 caractères et description 70–170, uniques par page et par langue ; `seoTitle` dans le frontmatter de chaque page de doc | `src/i18n*.ts`, `src/content/docs/**` |
| Langues | `canonical`, `hreflang` en / fr / x-default sur chaque page et dans le plan du site | `src/layouts/Base.astro`, `src/pages/sitemap.xml.ts` |
| Robots | `index, follow, max-image-preview:large, max-snippet:-1` ; 404 en `noindex, follow` ; `robots.txt` avec le plan du site | `Base.astro`, `src/routeData.ts`, `src/pages/robots.txt.ts` |
| Partage | Open Graph et Twitter Card complets (image 1200×630 par page de doc, texte alternatif, type) | idem |
| Données structurées | `Organization`, `WebSite`, `SoftwareApplication` (captures, liste des fonctions, licence, gratuit), `WebPage` sur chaque page, `BreadcrumbList`, `TechArticle` avec `dateModified` (git) sur la doc, `FAQPage` sur la FAQ | `Base.astro`, `routeData.ts`, `faq.mdx` |
| Performance | pages statiques précompressées (brotli, gzip), images avec dimensions (pas de décalage de mise en page), police principale préchargée, vidéos sans préchargement | `astro.config.mjs`, composants |
| Moteurs de réponse | `/llms.txt` (résumé et plan de la doc, fabriqué à la construction) | `src/pages/llms.txt.ts` |
| Confiance | `/.well-known/security.txt`, `/site.webmanifest` | `src/pages/.well-known/`, `public/` |
| Garde-fou | `node scripts/check-seo.mjs` (CI, workflow Site) vérifie tout ce qui précède | `scripts/check-seo.mjs` |
| Mesure | Umami facultatif, réglé par le `.env` du serveur, sans reconstruire ; événements `download`, `demo`, `github`, `install-zip`, `install-command`, `download-header` | `site/server`, `.env.example` |

## À faire vous-même

### 1. Umami (mesure d'audience)

1. Dans Umami : *Settings → Websites → Add website*, domaine `looty.untypequicode.fr`.
2. Copier l'identifiant du site (*Edit → Tracking code* : `data-website-id`) et l'adresse du script (`https://<votre-umami>/script.js`).
3. Dans le `.env` du serveur du site :
   ```
   UMAMI_SCRIPT_URL=https://<votre-umami>/script.js
   UMAMI_WEBSITE_ID=<identifiant>
   ```
   puis `docker compose -f docker-compose.prod.yml up -d`. Ouvrir le site, vérifier dans Umami la visite en temps réel.
   Facultatif : `UMAMI_HOST_URL` si les mesures partent vers une autre adresse que celle du script, `UMAMI_DOMAINS` pour
   compter d'autres domaines que celui de `SITE_URL`. Une valeur invalide désactive le suivi (message dans le journal du conteneur).
4. Le suivi respecte « Do Not Track » et ne compte que le domaine de `SITE_URL`. Les bloqueurs de publicité bloquent souvent
   `script.js` d'Umami : pour limiter la perte, renommez le script côté Umami (`TRACKER_SCRIPT_NAME`, ex. `stats.js`) et mettez la
   nouvelle adresse dans `UMAMI_SCRIPT_URL`.
5. Dans Umami, les événements de clic apparaissent sous *Events* (le téléchargement porte la plateforme en propriété).

### 2. Google Search Console

1. <https://search.google.com/search-console> → *Ajouter une propriété* → **Domaine** `untypequicode.fr` (couvre le site, la démo et
   les sous-domaines) → ajouter l'enregistrement **TXT** proposé dans le DNS. Préférez le DNS : rien à mettre dans les pages.
2. *Sitemaps* → envoyer `https://looty.untypequicode.fr/sitemap.xml`.
3. *Inspection de l'URL* → demander l'indexation de `/`, `/fr/`, `/features/`, `/fr/features/`, `/docs/`, `/fr/docs/`.
4. Après 1 à 2 semaines : *Pages* (pages exclues et pourquoi), *Améliorations* (fil d'Ariane, FAQ, logiciel), *Core Web Vitals*.
5. Tester une page : <https://search.google.com/test/rich-results> et <https://validator.schema.org>.

### 3. Bing Webmaster Tools (Bing, DuckDuckGo, Ecosia, Qwant, ChatGPT Search)

<https://www.bing.com/webmasters> → *Importer depuis Google Search Console* (le plus rapide), ou ajouter le site par DNS, puis
envoyer le même plan du site. ChatGPT Search et Copilot s'appuient sur l'index de Bing : cette étape compte.

### 4. Démo et autres sous-domaines

- La démo (`demo.looty…`) envoie `X-Robots-Tag: noindex` : vérifiez-le après chaque déploiement (`curl -sI https://demo.looty.untypequicode.fr | grep -i robots`).
- Votre instance de production et Umami ne doivent pas être indexés non plus : ajoutez le même en-tête dans Traefik si ce n'est pas fait.
- Activez HSTS dans Traefik pour le site (`stsSeconds=31536000`, `stsIncludeSubdomains`) : HTTPS strict, signal de qualité.

### 5. Liens entrants (le levier le plus fort, que le code ne peut pas faire)

- Dépôt GitHub : *About* → mettre l'adresse du site, une description courte, et les sujets (`self-hosted`, `kanban`, `notion-alternative`,
  `trello-alternative`, `caldav`, `collaborative-editing`, `open-source`, `nixos`, `docker`).
- Listes « awesome » : proposer Looty à **awesome-selfhosted** (section *Software Development – Project Management* ou *Note-taking*),
  awesome-nixos, awesome-sysadmin.
- Annuaires d'alternatives : AlternativeTo (en face de Notion, Trello, Vikunja…), Framalibre, Slant, OpenAlternative, selfh.st.
- Fiches des magasins : F-Droid, Flathub, winget pointent vers le site (vérifier le champ « site web » de chaque fiche).
- Annonces : r/selfhosted, r/opensource, Lobsters, Hacker News (*Show HN*), LinuxFr.org (dépêche en français), journaux des
  universités si Looty sert à l'enseignement (Moodle).

### 6. Contenu (ce qui fait monter sur les requêtes)

- Ajouter des pages de comparaison sur les requêtes qui ont du volume : Planka, Wekan, Kanboard, Jira, Asana, ClickUp, AFFiNE, Outline,
  Nextcloud. Même modèle que `docs/compare/vs/*` (faits vérifiables, forces et limites, quand choisir lequel).
- Pages de cas d'usage : « gestionnaire de tâches auto-hébergé pour association », « pour une classe ou un laboratoire (Moodle, LaTeX) »,
  « remplacer Notion sur son serveur ».
- Un journal des versions public (page « Nouveautés ») : du contenu frais et daté à chaque version.

### 7. Suivi régulier

- Chaque mois : Search Console (requêtes, clics, pages qui perdent), Umami (pages d'entrée, téléchargements par plateforme).
- Après une refonte de page : `npm run build && node scripts/check-seo.mjs`, puis Lighthouse (onglet *Lighthouse* de Chrome, viser 100 en SEO).
- Les captures et images d'aperçu se refont avec `tools/screenshots.mjs` et `tools/og.mjs` (voir README).
