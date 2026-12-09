# Polices des diapositives (issue #528)

Huit polices libres, toutes sous licence SIL Open Font License 1.1 (OFL-1.1), livrées par les paquets `@fontsource` déjà
utilisés par les thèmes (aucun CDN, fichiers woff2 servis par Looty, `font-display: swap`). Chargées à la demande par
`frontend/app/slides/fontLoader.ts`, seulement quand une zone de texte les utilise. Liste : `frontend/app/slides/fonts.ts`
(un identifiant inconnu retombe sur la police du thème ; le serveur ne valide pas cette propriété).

| Identifiant | Police | Genre | Paquet | Licence |
|---|---|---|---|---|
| `inter` | Inter | sans | `@fontsource-variable/inter` | OFL-1.1 |
| `figtree` | Figtree | sans | `@fontsource-variable/figtree` | OFL-1.1 |
| `plex-sans` | IBM Plex Sans | sans | `@fontsource-variable/ibm-plex-sans` | OFL-1.1 |
| `newsreader` | Newsreader | serif | `@fontsource-variable/newsreader` | OFL-1.1 |
| `bricolage` | Bricolage Grotesque | titrage | `@fontsource-variable/bricolage-grotesque` | OFL-1.1 |
| `big-shoulders` | Big Shoulders Display | titrage | `@fontsource-variable/big-shoulders-display` | OFL-1.1 |
| `jetbrains-mono` | JetBrains Mono | chasse fixe | `@fontsource-variable/jetbrains-mono` | OFL-1.1 |
| `plex-mono` | IBM Plex Mono | chasse fixe | `@fontsource/ibm-plex-mono` | OFL-1.1 |

Le texte de la licence accompagne chaque paquet (`LICENSE` dans `node_modules/@fontsource*/<nom>`). La propriété
`props.font` d'un élément texte porte l'identifiant ; absente ou inconnue, la zone garde la police du thème. Avec un thème de présentation (#526), « Police du thème » est la police du thème choisi (celle du texte courant, `--font`), et le sélecteur l'affiche dans cette police ; les formules KaTeX gardent les polices de KaTeX.
