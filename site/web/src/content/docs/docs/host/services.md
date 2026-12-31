---
title: "Email, push, Moodle, Jupyter and storage"
seoTitle: "Looty email, push, Moodle, Jupyter and file storage"
description: "Set up Looty optional services: SMTP email, Web Push and UnifiedPush notifications, Moodle, Jupyter and file storage, from the admin settings or variables."
---

## Email (SMTP)

Set it up in *Administration > Services & storage > Email* (recommended), or with variables as a fallback: `SMTP_HOST`, `SMTP_FROM` (both required to enable it), `SMTP_PORT`, `SMTP_SECURITY` (`starttls`, `tls`, `none`), `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM_NAME`. The compose files pass these from `.env`.

## Tasks by email (IMAP)

Members can write to a mailbox reserved for Looty and find a task (see [Mail](/docs/use/features/mail/)). Set it up in *Administration > Services & storage > Email*:

Set up [sending email](#email-smtp) first: that account sends the test message, and the links that confirm members' other addresses.

1. Create a mailbox used for nothing else, for example `looty@example.com`. Your provider must deliver "+" addresses (`looty+site@example.com`) to it.
2. Enter its address and password, check the suggested server, then choose **Connect and test**. Looty creates a `Looty-processed` folder and sends a test message to a "+" address of this mailbox. If it cannot be sent, nothing is saved and the error is shown.
3. The feature turns on when that message arrives, usually within a minute.
4. Give Looty's address to the members. They also find it in the Mail page.

| Provider | Good to know |
|---|---|
| Gmail, Google Workspace | Needs an [app password](https://support.google.com/accounts/answer/185833), and so 2-Step Verification. |
| iCloud, Fastmail | Needs an app password. |
| Outlook.com, Microsoft 365 | Does not work: Microsoft no longer accepts IMAP with a password. |
| Other | Ask whether "+" addresses (*subaddressing*) are delivered. |

Looty reads the messages that arrive after the setup and leaves older ones alone. Processed messages move to the `Looty-processed` folder and are deleted after 30 days (15 to 365). Only members are recognised. Anyone else is ignored without a reply, and the last 30 refusals are listed on the same page.

To check who wrote a message, the server looks up DKIM keys and needs outgoing DNS. A mailbox on a private network needs `CALDAV_ALLOW_PRIVATE=true`.

### If it does not work

- **The test message does not arrive**: look for it in the spam folder and move it to the inbox. If it is nowhere, the provider does not deliver "+" addresses.
- **"Looty can't read the mailbox"**: the password has probably changed. Enter the new one under *Mailbox connection*. Emails that arrived in the meantime will be processed.
- **A member's email is refused**: the *Emails not acted on* list gives the reason. Most often, the member wrote from an address that is not confirmed on their account. With OIDC sign-in, the address is recognised at the next sign-in if the provider declares it verified (`email_verified`); otherwise the member confirms it with a link.
- **An email is in `Looty-processed` but no task shows up**: Looty read it and made a decision. If it is not in *Emails not acted on*, it is waiting for its author to confirm it in their Looty inbox, or the task is in their default board.
- **You are testing with Looty's own mailbox**: write from a member's address, not from that mailbox.

## Push notifications

- **Web Push** (browsers and iPhone web app) works out of the box: Looty creates its own VAPID key on first use and stores it encrypted. Your instance must be served over HTTPS and be able to reach the push services of the browsers.
- **UnifiedPush** (Android): people install a UnifiedPush distributor (for example ntfy) on their phone and choose it in the app. You can run your own distributor server; nothing to set in Looty.

## Moodle

People link their own Moodle account from their settings; nothing is required on the instance. Optional tuning: `MOODLE_POLL_SECONDS`, `MOODLE_CACHE_MB`, `MOODLE_CACHE_FILE_MB` (not passed by the compose files: add them in a `docker-compose.override.yml`).

## Jupyter

Project Jupyter servers are contacted by the Looty server only. By default servers on a private network or over `http` are refused: set `JUPYTER_ALLOW_PRIVATE=true` if your Jupyter server runs on your LAN or the same host. To let people use their own computer as a Jupyter server without opening any port, see [PC tunnels](/docs/host/operate/tunnels/).

## CalDAV and AI providers

External CalDAV servers on a private network need `CALDAV_ALLOW_PRIVATE=true`; AI providers on a private network (for example Ollama) need `AI_ALLOW_PRIVATE=true`.

## External storage

[External storage](/docs/use/features/external-storage/) (Nextcloud, a NAS…) works without any setting when its address is public and uses `https://`. A server on a private network or over `http` is refused, unless you allow it in `.env`:

```sh
# .env
STORAGE_ALLOW_PRIVATE=true
```

If you installed Looty before 0.132.0, also add this line to `docker-compose.yml`, under `backend` > `environment`, exactly as written: the value itself stays in `.env` ([why](/docs/host/operate/updates/#new-variables)).

```yaml
# docker-compose.yml
      STORAGE_ALLOW_PRIVATE: ${STORAGE_ALLOW_PRIVATE:-false}
```

Then run `docker compose up -d`. This lets everyone on the instance make your server contact machines on your network.

## Google Drive

Lets people attach files from their Google Drive to pages and tasks. Google Drive stays hidden until you set a client, free of charge, in the Google Cloud console. *Administration > Instance > Google Drive* shows what is missing, and the exact redirect address to copy.

You need a public `https://` address with a domain name: Google refuses IP addresses and plain http, except for `localhost`.

1. **Project.** In the [Google Cloud console](https://console.cloud.google.com/), create a project, or open the one you use for [Google sign-in](/docs/host/sign-in/google/).
2. **APIs.** Enable the [Google Drive API](https://console.cloud.google.com/apis/library/drive.googleapis.com) and the [Google Picker API](https://console.cloud.google.com/apis/library/picker.googleapis.com) in this project.
3. **Consent screen.** Open the [Google Auth platform](https://console.cloud.google.com/auth/overview). If it is not set up yet, select **Get started**, then give a name (people see it), your email and the audience: *Internal* if everyone belongs to your Google Workspace, *External* otherwise.
4. **Permission.** In *Data access*, add the scope `https://www.googleapis.com/auth/drive.file`. Looty asks for no other: it only reaches the files people choose, so Google does not require its security assessment.
5. **People.** With an *External* audience, the app starts in *Testing*: in *Audience*, add each person as a test user, or publish the app to open it to everyone. The 7-day limit on access in testing does not matter here, because Looty keeps no Google access.
6. **Client.** In *Clients*, create a client of type **Web application**. Under *Authorized redirect URIs*, paste the address shown by Looty: `https://looty.example.org/google-drive`, with your own domain. Leave the JavaScript origins empty.
7. **Secret.** Copy the client ID and the client secret as soon as the client is created: **Google shows the secret only once**. If you lost it, or if you reuse the client of Google sign-in without having kept its secret, open the client and add a new secret.
8. **Looty.** Add both values to `.env`, then run `docker compose up -d`:

```sh
# .env
GOOGLE_DRIVE_CLIENT_ID=<id>.apps.googleusercontent.com
GOOGLE_DRIVE_CLIENT_SECRET=<secret>
```

If you installed Looty before 0.132.0, also add these lines to `docker-compose.yml`, under `backend` > `environment`, exactly as written: the values themselves stay in `.env` ([why](/docs/host/operate/updates/#new-variables)).

```yaml
# docker-compose.yml
      GOOGLE_DRIVE_CLIENT_ID: ${GOOGLE_DRIVE_CLIENT_ID:-}
      GOOGLE_DRIVE_CLIENT_SECRET: ${GOOGLE_DRIVE_CLIENT_SECRET:-}
```

9. **Check.** *Administration > Instance > Google Drive* asks Google whether it accepts the client. It cannot check the redirect address or the APIs: attach a file from Google Drive to a page to be sure.

| What you see | What to do |
|---|---|
| Looty: not turned on yet, or a variable is missing, although `.env` is filled in | The variables do not reach the container: add the lines above to `docker-compose.yml`, then run `docker compose up -d`. `docker compose restart` is not enough. |
| Looty: Google refuses the client | The ID or the secret is wrong, or the client was deleted. Copy them again, without spaces. |
| Google: `redirect_uri_mismatch` | The redirect address of the client is not exactly the one shown by Looty. A change can take a few minutes to apply. |
| Google: `access_denied` | The app is in testing and this person is not a test user, or it is internal and they are outside your Google Workspace. |
| The files were chosen, but Looty says that the storage denies access | The Google Drive API is not enabled in the project of the client. |

## File storage

Uploads are kept in `./backend/uploads` and backups in `./backend/backups` next to the compose file (mounted into the backend). PostgreSQL data is in `./data/postgres` (`LOOTY_DB_DATA` changes it). Include all of them in your backups. LaTeX needs a compiler in the backend image or in `LATEX_BIN_DIR`.
