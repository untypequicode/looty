---
title: "API, access tokens and webhooks"
seoTitle: "Looty API, access tokens and webhooks (OpenAPI)"
description: "Connect scripts, n8n or bots to Looty through the HTTP API: OpenAPI specification, personal access tokens sent as Bearer tokens, and signed webhooks."
---

Looty has a documented HTTP API for integrations. The **OpenAPI** specification of the stable routes is served by your instance at `/api/openapi.json` (import it in Postman, Insomnia or a client generator).

## Personal access tokens

Create one in **Settings > Security & access > API tokens**. Send it as `Authorization: Bearer looty_...`.

```sh
curl -H "Authorization: Bearer looty_..." https://looty.example.org/api/workspaces
```

A token acts as you and **never has more rights than you**: if you lose access to a workspace, so does the token. It can be narrower:

- **Read only**: only `GET` requests are accepted.
- **Chosen workspaces**: it can only reach the workspaces you tick; everything else answers `403 token_workspace_scope`. A token limited to workspaces cannot use routes that are not tied to a workspace (mail, settings…).
- **Expiry**: after the date it answers `401 token_expired`.

A token can never create or revoke tokens, manage [incoming webhooks](/docs/use/features/incoming-webhooks/), nor ask to delete your account. Revoke a token from the same page: it stops working immediately. Tokens are separate from the app passwords used for CalDAV.

The token is shown once, at creation: only a fingerprint is stored.

The [command line](/docs/use/features/command-line/) is a ready-made client that uses such a token.

## Text of a page in Markdown

| Route | Does |
| --- | --- |
| `GET /api/pages/{page}/markdown` | returns `title`, `markdown`, `can_edit` and `omitted` (what Markdown cannot carry: images, embeds…) |
| `PUT /api/pages/{page}/markdown` | body `{ "markdown": "…", "mode": "append" }` or `"replace"`; the previous version stays in the history |

Replacing answers `409 page_has_more_than_text` when it would lose an image, an embed or a comment.

## Webhooks

These messages go from Looty to your tools. To create tasks from another tool, use an [incoming webhook](/docs/use/features/incoming-webhooks/).

Workspace administrators add webhooks in **Settings > Webhooks**: an `https://` address and the events to send.

| Event | Sent when |
| --- | --- |
| `task.created` | a task is created |
| `task.updated` | a task changes or moves |
| `task.completed` | a task becomes completed |
| `page.updated` | a document's title, icon, place or content is saved through the app or the API (not every keystroke of live editing) |
| `event.created` | a calendar event is created |
| `announcement.published` | an announcement is published |
| `slides.created` | a presentation is created |
| `slides.updated` | a presentation was edited: sent at most once per minute per presentation, and an edit made during the wait is sent when the minute is over |
| `slides.deleted` | a presentation is moved to the trash or deleted (once; restoring it or emptying the trash sends nothing) |

Personal items are never sent, and a personal space has no webhooks. Presentation events carry only `id` (the page), `workspace_id`, `title`, `slide_count` and `updated_at`, never the content of the slides: fetch it with the API below.

## Presentations through the API

A presentation is a page opened as slides. Four read-only routes (any token, including a read-only one) return it to anyone who can read the page; without access, or for a page that is not a presentation, they answer `404`.

| Route | Returns |
| --- | --- |
| `GET /api/workspaces/{workspace}/pages/presentations` | the presentations of the workspace you can read, newest first: `total`, `limit`, `offset` and `presentations` (`id`, `title`, `slide_count`, `updated_at`); query parameters `limit` (50 by default, 200 at most) and `offset` |
| `GET /api/workspaces/{workspace}/pages/{page}/presentation` | JSON outline: `id`, `title`, `slide_count`, `updated_at` and `slides` (`index`, `title`, `text` in Markdown) |
| `GET /api/workspaces/{workspace}/pages/{page}/presentation/notes` | JSON list of `{ index, title, notes }`, the speaker notes of each slide |
| `GET /api/workspaces/{workspace}/pages/{page}/presentation/export.md` | the whole presentation as Markdown (`text/markdown`), the same as **Export > Markdown** in the editor; notes are `<!-- notes: ... -->` comments |

```sh
curl -H "Authorization: Bearer looty_..." \
  https://looty.example.org/api/workspaces/$WS/pages/$PAGE/presentation/export.md
```

The outline is refreshed each time the presentation is saved by the live editor. A presentation not opened since this feature was added returns an empty outline until someone opens and edits it.

Each delivery is a `POST` with a JSON body `{ "id", "event", "workspace_id", "created_at", "data" }` and these headers:

- `X-Looty-Event`, `X-Looty-Delivery` (unique id of the delivery, to ignore duplicates)
- `X-Looty-Timestamp` (seconds since 1970)
- `X-Looty-Signature: sha256=<hex>`, the HMAC-SHA256 of `<timestamp>.<raw body>` with the secret shown when you created the webhook.

Verify the signature and reject old timestamps (for example older than 5 minutes). A `2xx` answer means delivered. Otherwise Looty retries after 1 minute, 5 minutes, 30 minutes, 2 hours and 12 hours, then gives up; ten abandoned deliveries in a row switch the webhook off. The **delivery log** (30 days) shows each attempt, and **Send a test** sends a `ping`.

Looty does not call private network addresses (localhost, 10.x, 192.168.x…) unless the instance administrator sets `WEBHOOKS_ALLOW_PRIVATE=true`.
