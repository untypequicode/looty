---
title: "API, jetons d’accès et webhooks"
seoTitle: "API Looty : jetons d’accès personnels et webhooks"
description: "API HTTP de Looty : spécification OpenAPI, jetons d’accès personnels en lecture seule ou limités à des espaces, et webhooks signés pour n8n et bots."
---

Looty a une API HTTP documentée pour les intégrations. La spécification **OpenAPI** des routes stables est servie par votre instance sur `/api/openapi.json` (à importer dans Postman, Insomnia ou un générateur de client).

## Jetons d’accès personnels

Créez-en un dans **Réglages > Sécurité et accès > Jetons d’API**. Envoyez-le avec `Authorization: Bearer looty_...`.

```sh
curl -H "Authorization: Bearer looty_..." https://looty.example.org/api/workspaces
```

Un jeton agit en votre nom et **n’a jamais plus de droits que vous** : si vous perdez l’accès à un espace, le jeton aussi. Il peut être plus étroit :

- **Lecture seule** : seules les requêtes `GET` sont acceptées.
- **Espaces choisis** : il n’atteint que les espaces cochés ; le reste répond `403 token_workspace_scope`. Un jeton limité à des espaces ne peut pas utiliser les routes qui ne dépendent pas d’un espace (courrier, réglages…).
- **Expiration** : passé la date, il répond `401 token_expired`.

Un jeton ne peut jamais créer ni révoquer de jetons, ni gérer les [webhooks entrants](/fr/docs/use/features/incoming-webhooks/), ni demander la suppression de votre compte. Révoquez un jeton depuis la même page : il cesse de fonctionner immédiatement. Les jetons sont distincts des mots de passe d’application utilisés pour CalDAV.

Le jeton n’est affiché qu’une fois, à la création : seule son empreinte est conservée.

La [ligne de commande](/fr/docs/use/features/command-line/) est un client tout prêt qui utilise un tel jeton.

## Le texte d’une page en Markdown

| Route | Effet |
| --- | --- |
| `GET /api/pages/{page}/markdown` | renvoie `title`, `markdown`, `can_edit` et `omitted` (ce que Markdown ne peut pas porter : images, contenus intégrés…) |
| `PUT /api/pages/{page}/markdown` | corps `{ "markdown": "…", "mode": "append" }` ou `"replace"` ; la version précédente reste dans l’historique |

Un remplacement répond `409 page_has_more_than_text` s’il devait perdre une image, un contenu intégré ou un commentaire.

## Webhooks

Ces messages vont de Looty vers vos outils. Pour créer des tâches depuis un autre outil, utilisez un [webhook entrant](/fr/docs/use/features/incoming-webhooks/).

Les administrateurs d’un espace ajoutent des webhooks dans **Réglages > Webhooks** : une adresse `https://` et les événements à envoyer.

| Événement | Envoyé quand |
| --- | --- |
| `task.created` | une tâche est créée |
| `task.updated` | une tâche change ou se déplace |
| `task.completed` | une tâche passe à terminée |
| `page.updated` | le titre, l’icône, la place ou le contenu d’un document est enregistré par l’application ou l’API (pas chaque frappe de l’édition en direct) |
| `event.created` | un événement du calendrier est créé |
| `announcement.published` | une annonce est publiée |
| `slides.created` | une présentation est créée |
| `slides.updated` | une présentation a été modifiée : envoyé au plus une fois par minute et par présentation, et une modification faite pendant l’attente part quand la minute est écoulée |
| `slides.deleted` | une présentation est mise à la corbeille ou supprimée (une seule fois ; la restaurer ou vider la corbeille n’envoie rien) |

Les éléments personnels ne sont jamais envoyés, et un espace perso n’a pas de webhooks. Les événements de présentation ne portent que `id` (la page), `workspace_id`, `title`, `slide_count` et `updated_at`, jamais le contenu des diapositives : récupérez-le avec l’API ci-dessous.

## Présentations par l’API

Une présentation est une page ouverte en diapositives. Quatre routes en lecture seule (tout jeton, y compris en lecture seule) la renvoient à toute personne qui peut lire la page ; sans accès, ou pour une page qui n’est pas une présentation, elles répondent `404`.

| Route | Renvoie |
| --- | --- |
| `GET /api/workspaces/{espace}/pages/presentations` | les présentations de l’espace que vous pouvez lire, les plus récentes d’abord : `total`, `limit`, `offset` et `presentations` (`id`, `title`, `slide_count`, `updated_at`) ; paramètres `limit` (50 par défaut, 200 au plus) et `offset` |
| `GET /api/workspaces/{espace}/pages/{page}/presentation` | le plan en JSON : `id`, `title`, `slide_count`, `updated_at` et `slides` (`index`, `title`, `text` en Markdown) |
| `GET /api/workspaces/{espace}/pages/{page}/presentation/notes` | la liste JSON `{ index, title, notes }`, les notes du présentateur de chaque diapositive |
| `GET /api/workspaces/{espace}/pages/{page}/presentation/export.md` | toute la présentation en Markdown (`text/markdown`), comme **Exporter > Markdown** dans l’éditeur ; les notes sont des commentaires `<!-- notes: ... -->` |

```sh
curl -H "Authorization: Bearer looty_..." \
  https://looty.example.org/api/workspaces/$WS/pages/$PAGE/presentation/export.md
```

Le plan est mis à jour à chaque enregistrement de la présentation par l’éditeur en direct. Une présentation non rouverte depuis l’ajout de cette fonction renvoie un plan vide tant que personne ne l’a ouverte et modifiée.

Chaque livraison est un `POST` avec un corps JSON `{ "id", "event", "workspace_id", "created_at", "data" }` et ces en-têtes :

- `X-Looty-Event`, `X-Looty-Delivery` (identifiant unique de la livraison, pour ignorer les doublons)
- `X-Looty-Timestamp` (secondes depuis 1970)
- `X-Looty-Signature: sha256=<hex>`, le HMAC-SHA256 de `<horodatage>.<corps brut>` avec le secret affiché à la création du webhook.

Vérifiez la signature et refusez les horodatages trop anciens (par exemple plus de 5 minutes). Une réponse `2xx` vaut livraison réussie. Sinon Looty réessaie après 1 minute, 5 minutes, 30 minutes, 2 heures et 12 heures, puis abandonne ; dix livraisons abandonnées d’affilée désactivent le webhook. Le **journal des livraisons** (30 jours) montre chaque tentative, et **Envoyer un test** envoie un `ping`.

Looty n’appelle pas les adresses du réseau privé (localhost, 10.x, 192.168.x…) sauf si l’administrateur de l’instance définit `WEBHOOKS_ALLOW_PRIVATE=true`.
