---
title: "Privacy policy"
seoTitle: "Looty privacy policy: apps, server and website"
description: "What the Looty apps store on your device, what they send to your own Looty server, the services you can connect, how long data is kept and how to delete it."
---

*Last updated: 31 December 2026.*

This policy covers the Looty software: the desktop app for Windows and Linux, the Android app, the web app and the Looty server. It also covers this website and the public demo.

## In short

- Looty is free software that you, your team or your school host. **There is no central Looty service**: the apps send your content to the Looty server you choose, not to the project.
- The desktop and Android apps contain no advertising, no telemetry and no crash reporting sent to the project.
- The project does not sell data and has no access to your server.

## Who is responsible

- **Your Looty server** is run by a person or an organization, called the administrator here: your school, your company, a friend or yourself. They decide who has an account, what is enabled and how long data is kept. They are responsible for the data on that server, and are the right contact for any request about it.
- **The Looty project** is maintained by [untypequicode](https://github.com/untypequicode). It is responsible only for this website and for the public demo.

## What the desktop app keeps on your device

The app needs a server address and an account on that server. It keeps on your computer:

| Data | Purpose | Protection and duration |
| --- | --- | --- |
| Server address and preferences | Connect and remember your choices | Until you change or delete them |
| Session cookies | Stay signed in | Encrypted with a key kept in the Windows Credential Manager or the Linux keyring. If no keyring is available, they are stored unencrypted in your user folder. No longer valid once you sign out, deleted when you change server |
| Offline copy of what you opened: boards, tasks, documents, calendars, mail, files | Read without a connection | Not encrypted by Looty. Since version 0.10.0, entries unused for 30 days are removed and the total is limited to 500 MB. Deleted when you sign out or change server |
| Changes made offline | Send them when the server is back | Until they are sent, or until you sign out or change server (the app asks first if some are waiting) |
| Local copies of documents opened in the editor, and display settings | Edit offline and merge | In the storage of the app's web view. The documents are deleted when you sign out or change server, **since version 0.10.2**. The display settings stay |
| Technical log | Diagnose a problem | At most 3 daily files. Never sent |

The offline copy is not encrypted by Looty: protect your computer with a session password and disk encryption.

The Android app also keeps an offline copy of your content and your session on the device, in its private storage, which is left out of Android backups.

### Delete the data on your device

1. **Sign out** in the app: this deletes the offline copy and the local documents. You must be connected to the server. Before version 0.10.2, the documents opened in the editor stayed, and changing server did not delete the copy of the previous one: update the app first.
2. Uninstall the app. On Windows, tick the option that deletes the application data: it removes the storage of the web view.
3. Delete what is left, if you wish. On Windows: the `looty` folders in `%APPDATA%` and `%LOCALAPPDATA%`. On Linux: `looty` in `~/.config`, `~/.local/share`, `~/.local/state` and `~/.cache`, and `~/.local/share/app.looty.desktop`.

On Android, uninstalling the app or clearing its storage deletes everything.

## What is sent to your Looty server

The apps synchronize with the server you chose. Depending on what you use, it stores:

- **your account**: name, email address, picture, sign-in method, roles and groups;
- **your content**: tasks, comments, documents, files, calendars, projects, trainings, and their history;
- **the connections you add** (mail, calendars, Moodle, Jupyter, AI, GitHub): addresses, passwords and tokens, encrypted by the server;
- **activity**: pages viewed, sessions and actions, shown to administrators as usage statistics;
- **security data**: failed sign-in attempts, with the email address or IP address.

People see your content according to the rights set in each workspace. A public link, a published website or a portal is visible to whoever has access to it. The administrator has technical access to the server and to its database.

## Voice and video calls

Audio, video and shared screens go directly between participants, encrypted. Looty does not record them. Participants can see each other's IP addresses. To set up the connection, the app contacts a STUN server, which sees your IP address: Google's by default, unless the administrator chose another. The administrator can also set up a relay, which then carries the encrypted streams. The microphone, camera and screen are used only when you turn them on.

## Other services

Looty contacts other services only for the features below. Each service applies its own privacy policy.

| Service | When | What it receives |
| --- | --- | --- |
| Identity provider | If your server uses one to sign in | What is needed to sign you in |
| Mail provider (IMAP, SMTP) | If you connect a mailbox, or if the server sends emails | Your credentials for that mailbox, and the messages you read or send |
| CalDAV and calendar feeds | If you add a calendar | Your credentials for it, and the synchronized events and tasks |
| Moodle | If you link your account | Your Moodle token and your requests |
| Jupyter, PC tunnel | If a project uses one | The code and files that are run |
| AI provider (OpenAI, Anthropic, Google, Perplexity or a server you choose) | If you add a connection to the assistant | Your messages, and the content you attach or that the assistant reads with your rights |
| External AI tools (MCP) | If you connect one | What the tool reads in the workspaces you chose |
| GitHub | If you link a board | The linked issues and comments |
| Push services (browser vendor, UnifiedPush distributor) | If you turn on push notifications in a browser or on Android | The delivery address of your device and an encrypted message |
| Webhooks | If an administrator adds one | The chosen events |
| jsDelivr and package repositories | If you run a Python or R notebook in the app | Your IP address and the names of the libraries |
| Sites whose images or videos are embedded in your content | When you display them | Your IP address |
| Audience measurement (Umami) | Only if the administrator of your server set it up | Pages viewed on that server |

The project has no subcontractor that processes the content of your server, because it does not receive that content.

### Updates

- **Windows**: the app checks for a new version on GitHub every 6 hours, and downloads and installs it. GitHub sees your IP address and technical information about the request. No account and no content is sent.
- **Linux**: your package manager checks for updates at the address it is set up with.
- **Android**: the version from the website checks this website, or GitHub if it cannot be reached. The F-Droid version leaves updates to F-Droid.
- **Server**: it reads the list of versions on GitHub only if the administrator agreed.

On Windows, Looty displays its interface with Microsoft Edge WebView2, a component of the system covered by [Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement).

## How long data is kept on the server

Your content stays until you or someone with the right to do so deletes it. By default:

- a session ends after 14 days without use;
- failed sign-in attempts are deleted after one day;
- usage statistics are deleted after 400 days;
- emails sent to Looty to create tasks are deleted after 30 days, a period the administrator can change (15 to 365 days);
- if you ask for your account to be deleted, it is deleted after 14 days, a period the administrator can change. You can cancel until then.

Backups made by the administrator can keep deleted data for longer. Ask them how long.

## Your choices and your rights

- **Access and export**: in the settings of your account, download an archive of your data.
- **Correct**: change your profile and your content in the app.
- **Delete**: ask for your account to be deleted in the same settings. Your personal items are deleted. What you wrote in shared workspaces stays, under the name "Deleted user".
- **Withdraw your consent**: disconnect a service, revoke a key, turn off notifications, or refuse the microphone and camera, at any time. All these features are optional.
- **Object, restrict, or any other request**: write to the administrator of your server. In the European Union, you can also complain to your data protection authority (in France, the [CNIL](https://www.cnil.fr)).

## Security

Passwords and tokens for connected services are encrypted on the server, and passwords of local accounts are hashed. Files are served only to people who have the right to open them. The connection to the server is encrypted when its address starts with `https://`, which the administrator must set up. Windows updates are installed only if their signature is valid. No system is perfectly safe: report a vulnerability as explained in the [security policy](https://github.com/untypequicode/looty/blob/main/SECURITY.md).

## Children

Looty is not aimed at children in particular. A school that uses it with minors must make sure it has the consent or the legal basis it needs.

## This website and the demo

- **Website**: it needs no account and sets no advertising cookie. It measures its audience with [Umami](https://umami.is), installed on a server of the project: page viewed, site you came from, browser, system, language, screen size, type of device, country, and clicks on a few buttons such as download. Umami uses no cookie and does not store your IP address. Browsers that send "Do Not Track" are not measured. Your choice of theme stays in your browser. As with any website, the server receives your IP address in order to answer.
- **Downloads** can come from this website or from GitHub.
- **Public demo**: it contains fictional data. Your copy is deleted after about 24 hours. Until then, your IP address is kept with it to limit abuse. Do not enter personal data in it.

## Changes and contact

Changes to this policy are published on this page, with a new date. The [history of the page](https://github.com/untypequicode/looty/commits/main/site/web/src/content/docs/privacy.md) is public.

For a question about this policy, the website or the demo, open an [issue on GitHub](https://github.com/untypequicode/looty/issues). Issues are public: do not put personal data in them. For data on a Looty server, contact its administrator.
