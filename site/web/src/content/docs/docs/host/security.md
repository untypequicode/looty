---
title: "Security"
seoTitle: "Looty security: secrets, exposure and hardening"
description: "Secure a self-hosted Looty instance: strong secrets, never enabling LOOTY_DEV_LOGIN, what to expose, private network options, sign-in limits and uploads."
---

- **Secrets**: set a strong `DB_PASSWORD` and a random `LOOTY_SECRET_KEY` (`openssl rand -base64 32`). Never commit `.env`. Keep `LOOTY_SECRET_KEY` with your backups.
- **`LOOTY_DEV_LOGIN` must never be enabled** on a real instance: it lets anyone sign in as any user. It is not set by the compose files.
- **`LOOTY_DEMO`** is for a public demo only, in its own stack (`docker-compose.demo.yml`).
- **Exposure**: only the proxy should listen on ports 80 and 443. PostgreSQL and the three services stay on the internal Docker network: do not publish their ports.
- **Private networks**: leave `CALDAV_ALLOW_PRIVATE`, `STORAGE_ALLOW_PRIVATE`, `JUPYTER_ALLOW_PRIVATE` and `AI_ALLOW_PRIVATE` at `false` unless you need them; they let users make your server contact machines on your network.
- **Sign-in**: restrict who can create an account at your identity provider. With Google, restrict the consent screen. By default Looty accepts everyone your provider accepts: turn sign-ups off in Administration > Instance once your team is in. The *Diagnostic* page warns you while they are open.
- **Updates**: apply them regularly, after a backup.

## Before opening the instance to the internet

1. `BASE_URL` starts with `https://`. Session cookies are then sent over HTTPS only, and Looty tells browsers to use nothing else for this domain (HSTS, 180 days).
2. `DB_PASSWORD` and `LOOTY_SECRET_KEY` are set, random, and stored outside the server too. The installer generates them.
3. Your identity provider only accepts your team, with two-factor sign-in or passkeys. Sign in first: **the first account is the instance administrator**.
4. Sign-ups are off once everyone has joined. An invitation link does not create an account: turn them on again for the time a new person needs.
5. The proxy sets `X-Forwarded-For` itself: the sign-in limits rely on it. The Caddy file provided does it.
6. `docker compose ps` shows ports published by the proxy only (and by coturn if you use it).
7. `docker compose exec backend looty doctor` reports no error.
8. A backup is copied to another machine, and you have tried to restore it once.

## LaTeX projects

A LaTeX document is a program. On the server, Looty runs the TeX engine directly (never `latexmk`, so a `latexmkrc` in a project is ignored), with shell escape off, without the settings and secrets of the server in its environment and, in the Docker image, as a user without rights (`LATEX_UID`). For this, the first compilation closes `backend/uploads` and `backend/backups` to the other users of the machine: a backup script that copies them must run as root. If your team does not use LaTeX, an image built without it (`--build-arg WITH_LATEX=0`) removes the question.

## Typst projects

A Typst document is a program too. The server compiles it in a separate process, without network access, without its settings and secrets, with 4 GiB of memory and 30 seconds at most, and in the Docker image as the same user without rights as LaTeX (`LATEX_UID`). WebAssembly plugins that come with some packages run in Typst's interpreter, inside these limits, without access to the system.

Packages come only from Typst Universe (`packages.typst.org`), when someone who can edit a project asks for one. Set `TYPST_PACKAGE_REPOSITORY` to use an internal mirror, or turn the feature off in *Administration > Instance*. Without internet access, documents that import no package compile normally, and you can put packages by hand in `backend/uploads/typst/packages/preview/<name>/<version>` (or `local/<name>/<version>`, imported as `@local/<name>:<version>`).

## Uploaded files

Since 0.67.0 the files under `/uploads/` (images and attachments of pages, tasks, avatars) are **not public any more**.

- Each file is tied to the page, task or space it was uploaded for, and is served only to a signed-in person (session cookie, API token, the Android and desktop apps) who can read that page, task or space. Take the access away and the file stops loading at once, even for someone who still has its address. An answer is `404` for a signed-in person without access and `401` without sign-in.
- Public by design: avatars and the instance icon. A page shared with a **public link** serves its own images to anyone who has the link, and only those images, as long as the link exists.
- Files are never kept by a shared cache (`Cache-Control: private, no-cache`, `Vary: Cookie`); media support range requests.
- Files that existed before the update are tied to the first page, task or avatar that cites them during the migration. Files cited nowhere and with no known uploader are listed as **unattributed** (log line at startup and the `unattributed_files` count of the storage overview in the admin API) and only instance administrators can open them.
- **Handling unattributed files**: in the app, open Settings, Administration, **Storage**. The tile *Files without owner* (and the tab of the same name in the file list) lists them with their size and date. For each one you can **open** or **download** it to see what it is, **attach it to a page** (paste the page link: the file then follows that page access) or **delete** it (after confirmation). Nothing is deleted automatically, and `LOOTY_UPLOADS_PUBLIC` is not needed for this: instance administrators can always read them.
- A client that cannot send credentials can ask `GET /api/uploads/{name}/link` for a signed link valid 10 minutes. As a last resort, `LOOTY_UPLOADS_PUBLIC=true` brings back the old open behavior.
- Exports, backups and e-mails sent from Looty read the files from the server, not from this address: they are unchanged, except that an e-mail cannot attach a file its sender cannot open.

## Portals

A [portal](/docs/use/features/portals/) serves only the documents and files copied into its published version, never the workspace. Every request (page, image, file, training) goes through the same check of the portal's state and access mode. The common password is stored hashed (Argon2id) and attempts are limited. The copies are in `uploads/portals/`, included in backups. **Administration > Instance** can forbid portals open without an account.

A portal can have [its own domain](/docs/host/portal-domains/), given by an instance administrator. The server recognises it from the `Host` and `X-Forwarded-Host` headers, before anything else: it ignores the session and refuses every route except this portal's. A domain whose portal is gone stays closed until an administrator forgets it.

## AI tools (MCP)

People can connect an outside AI tool (Claude, an editor) to their workspaces. It reads what they chose, never beyond their rights, and writes only during an agreement they give from their browser, 24 hours at most. **What it reads leaves your server for the tool's provider.** To forbid it, turn off Administration > Instance > Claude and other tools: every call is blocked at once, connections are kept. Details: [Connect Claude and other AI tools](/docs/use/features/ai-tools/).

## PC tunnels

Details: [PC tunnels](/docs/host/operate/tunnels/).

A PC tunnel lets a person connect their own computer to a project (Jupyter, LaTeX) with an outgoing connection. **Members of the project can then run code on that computer**, so the feature is off until you turn it on and every limit is yours to set.

- **Turn on / off**: Administration > Instance > Tunnels. `LOOTY_TUNNELS=on` only gives the initial value, until the first save. Turning it off closes the tunnels in progress right away.
- **Limits**: tunnels per person, maximum token lifetime, simultaneous streams and bandwidth per tunnel, and the allowed kinds of service (`jupyter`, `latex`, `http`). A change applies to open tunnels within 15 seconds; a token that lives longer than the new maximum stops connecting.
- **Confirmation**: creating a tunnel requires the person to confirm (`ack_remote_code`) that members can run code on their PC. A tunnel can be limited to its owner (`owner_only`): other members of the project cannot use it.
- **Audit**: Administration > Instance shows who created, attached, connected, disconnected and revoked which tunnel, and when. Events older than the retention (90 days by default) are deleted. Tokens never appear in it.
- **Tokens**: stored hashed, shown once, revocable (the owner or an administrator), checked again every 15 seconds: a revoked, expired or suspended-account token is cut. The instance never reaches the PC's network, only the services the agent declares.
