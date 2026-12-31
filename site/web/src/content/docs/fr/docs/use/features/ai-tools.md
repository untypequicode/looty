---
title: "Relier Claude et d’autres outils d’IA"
seoTitle: "Relier Claude, VS Code ou un autre client MCP à Looty"
description: "Claude, Claude Code, VS Code, Codex ou Gemini CLI lisent les espaces Looty que vous choisissez et n’y écrivent qu’avec votre accord, pour une durée limitée (serveur MCP)."
---

Un outil d’IA extérieur à Looty peut lire vos pages, tableaux, tâches et événements, et y agir **à votre nom** : « lis le compte rendu de lundi et crée les tâches ». Chaque instance de Looty a pour cela un serveur MCP. MCP est la norme que ces outils utilisent pour parler à d’autres logiciels.

L’outil ne lit **que les espaces que vous choisissez**, et n’écrit **que pendant que vous l’autorisez**.

## Relier un outil

1. Dans Looty, ouvrez **Paramètres > Connexions > Claude et autres outils**, puis **Relier un outil**.
2. Donnez-lui un nom (il apparaît dans l’historique), cochez les espaces qu’il pourra lire et choisissez quand la connexion expire (90 jours par défaut).
3. Copiez l’adresse et la clé dans l’outil, comme ci-dessous. La clé n’est affichée qu’une fois.

L’adresse est `https://votre-instance/api/mcp`, sauf si votre instance a un domaine à part pour les autres outils : copiez celle que Looty affiche. Créez une connexion par outil : vous pourrez en révoquer une sans toucher aux autres.

### Claude (claude.ai et l’application de bureau)

1. Ouvrez [claude.ai/customize/connectors](https://claude.ai/customize/connectors), puis **Add**, **Add custom connector**.
2. Donnez l’adresse et continuez.
3. Choisissez **API key**, puis **Authorization: Bearer**, et collez la clé seule. Si le formulaire montre plutôt **Request headers**, choisissez `authorization` et entrez `Bearer ` suivi de la clé.

Claude appelle votre instance depuis les serveurs d’Anthropic : elle doit être accessible depuis Internet.

:::caution
**Avec un abonnement Claude Team ou Enterprise, ne reliez pas Looty de cette façon.** La clé appartient à toute l’organisation : tout le monde lirait vos espaces et agirait à votre nom. Utilisez plutôt Claude Code, qui garde la clé sur votre ordinateur.
:::

### Claude Code

```sh
claude mcp add --transport http looty https://looty.example.org/api/mcp --header "Authorization: Bearer VOTRE_CLÉ"
```

### VS Code

Créez `.vscode/mcp.json` dans votre projet. VS Code demande la clé la première fois : elle n’est pas écrite dans le fichier.

```json
{
  "inputs": [{ "type": "promptString", "id": "looty-key", "description": "Looty", "password": true }],
  "servers": {
    "looty": {
      "type": "http",
      "url": "https://looty.example.org/api/mcp",
      "headers": { "Authorization": "Bearer ${input:looty-key}" }
    }
  }
}
```

### Codex CLI

Dans le fichier `config.toml` de Codex :

```toml
[mcp_servers.looty]
url = "https://looty.example.org/api/mcp"
http_headers = { "Authorization" = "Bearer VOTRE_CLÉ" }
```

### Gemini CLI

```sh
gemini mcp add --transport http --header "Authorization: Bearer VOTRE_CLÉ" looty https://looty.example.org/api/mcp
```

Tout autre outil convient s’il accepte une adresse **Streamable HTTP** et un en-tête fixe. ChatGPT non : il exige une autre forme de connexion (OAuth), que Looty ne propose pas encore.

## Le laisser écrire

La première fois que l’outil veut écrire, Looty refuse et lui donne un lien. Ouvrez-le, connecté à Looty : vous voyez quel outil demande, pour quel espace, et vous choisissez combien de temps il pourra écrire, **de 15 minutes à 24 heures**. Dites ensuite à l’outil de continuer.

L’accord ne vaut que pour cet outil et cet espace. Quand il se termine, l’outil peut encore lire. Vous pouvez l’arrêter plus tôt dans **Paramètres > Connexions > Claude et autres outils**.

| Avec votre accord | Jamais |
| --- | --- |
| Créer un entraînement : QCM, questions ou fiches | Voir ou changer vos réponses |
| Créer, compléter, corriger, récrire ou renommer une page | Supprimer définitivement |
| Mettre une page à la corbeille, d’où vous pouvez la restaurer | Vider la corbeille |
| Créer un notebook, un projet LaTeX ou un site, écrire ses fichiers, compiler un projet LaTeX | Publier un site, retirer un dossier ou un fichier envoyé |
| Créer, modifier et déplacer une tâche | Partager, changer les permissions, administrer |
| Créer un événement | Mail, Moodle, fichiers du Drive, entraînements |
| Préparer un [portail](/fr/docs/use/features/portals/) : le créer, ajouter des sections, relier des pages et des entraînements, les ranger, les sortir, choisir son apparence et son accueil | Mettre un portail en ligne, choisir qui l’ouvre, changer son adresse, retirer, couper |

Pour lire, il peut lister une seule branche d’un grand espace, prendre jusqu’à vingt pages à la fois, et voir les images d’une page (4 Mo au plus chacune), dessins SVG compris. Il voit aussi les images d’un projet, et les dessins ou images vers lesquels votre texte fait un lien ; un grand dessin peut lui arriver en une seule image. Il lit une seule branche d’un grand portail, et lit le texte des PDF posés dans une page (pas celui d’un scan) et ce que dit un dessin : les textes de ses formes et les flèches entre elles. Il peut aussi recevoir le dessin en image, écriture manuscrite comprise ; le tracé est simplifié. Quand une page importée cite un fichier qui n’est jamais arrivé dans Looty, il en est prévenu : ajoutez vous-même le fichier à la page. Il reçoit aussi les commandes LaTeX de l’espace quand une page s’en sert.

Dans les pages qu’il écrit, il peut replier une partie, comme la correction d’un exercice, faire des liens vers vos autres pages et ajouter une image (10 Mo au plus). Il est prévenu quand une formule s’afficherait en erreur, pour la corriger.

Il ne dépasse jamais vos droits : une page que vous pouvez seulement lire reste en lecture seule pour l’outil. Une tâche liée à une issue GitHub est refusée, car la modifier renommerait ou fermerait l’issue à votre nom.

### Corriger sans rien perdre

Une correction remplace un passage précis : le reste de la page ne bouge pas. Un passage qui contient une image, une couleur ou un commentaire est refusé, car il serait perdu. La version d’avant est dans l’historique de la page.

Dans un projet, le fichier d’avant est gardé 30 jours. Retrouvez-le dans le menu du projet, **Versions avant un outil d’IA**. L’outil écrit les cellules d’un notebook mais ne les exécute pas : c’est vous qui les lancez.

### Pages et projets visibles hors de Looty

Même pendant un accord, rien n’est écrit directement sur une page qui a un [lien public](/fr/docs/use/features/sharing/). Looty met le changement de côté et donne un lien à l’outil : vous voyez le texte exact, et le passage qu’il remplace, puis vous acceptez ou refusez. Sans réponse, il disparaît au bout de 24 heures.

Un site publié, ou le projet d’une page qui a un lien public, ne peut pas être modifié par un outil : chaque enregistrement serait aussitôt en ligne.

### Portails

L’outil prépare le portail, puis demande à le publier. Vous ouvrez le lien et voyez la même liste que dans le portail : ce qui change, ce que les visiteurs liront, ce qui est laissé de côté. Décochez ce qui doit attendre, puis publiez ou refusez. Looty publie **ce que cette page a montré** : si le portail change entre-temps, rien ne sort et la liste est refaite.

L’outil peut masquer un élément, pas le retirer du portail. Il ne peut pas non plus y ajouter de fichiers ni d’entraînements : faites-le dans Looty.

## Ce qu’il laisse derrière lui

L’activité, l’historique des tâches et les versions d’une page indiquent « Ana, via Claude ». Une version est gardée avant chaque modification d’une page : vous pouvez [la restaurer](/fr/docs/use/features/documents/).

## Rester prudent

- Ce que l’outil lit est envoyé à son éditeur. Choisissez les espaces en conséquence.
- Les **éléments personnels** gardés dans des espaces partagés sont exclus, sauf si vous cochez la case. Votre espace perso est un espace comme les autres : il n’est lu que si vous le cochez.
- Une page peut contenir des instructions cachées, destinées à tromper une IA. N’acceptez une demande d’écriture que si vous venez de demander quelque chose, et préférez une durée courte.
- Une clé n’ouvre que ce serveur, pas l’[API](/fr/docs/use/features/api-webhooks/). Au moindre doute, révoquez-la : l’outil perd l’accès tout de suite.

## Pour les administrateurs

Le serveur est activé par défaut. **Administration > Instance > Claude et autres outils** bloque tous les appels d’un coup ; les connexions des personnes sont gardées et remarchent si vous le rallumez. Il n’est pas disponible dans la démo.
