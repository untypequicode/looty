---
title: "External storage"
seoTitle: "Attach Nextcloud, Google Drive and WebDAV files in Looty"
description: "Attach files from Nextcloud, OpenCloud, Seafile, a NAS or Google Drive to a document or a task in Looty, as a link or a copy, without synchronising anything."
---

Attach files you keep elsewhere to a document or a task, without downloading them first. Only you browse your files.

## Connect a storage

In *Settings > Connections > External storage*, or directly from the window where you choose files, select **Connect a storage**. The address of the server is usually enough: Looty finds the WebDAV folder.

| Service | What you need |
|---|---|
| Nextcloud | Its address. A Nextcloud window asks for your approval. Your password stays with Nextcloud: Looty receives an app password, listed in the Nextcloud security settings. |
| OpenCloud | An app token created in your account. It expires: select **Reconnect** and enter a new one. |
| ownCloud | An app password. |
| Seafile | WebDAV, which an administrator has to turn on. Encrypted libraries cannot be reached. |
| NAS and other servers | A username and a password, preferably just for Looty. If the folder is not found, enter its full WebDAV address. |

If the address is refused because it is on a local network, an administrator can allow it with [`STORAGE_ALLOW_PRIVATE`](/docs/host/services/#external-storage).

### Google Drive

There is nothing to connect: choose the **Google Drive** tab when you attach a file. Google opens its own window, and Looty can only access the files you choose there. If the tab is missing, an administrator has to [enable Google Drive](/docs/host/services/#google-drive).

## Attach files

- **In a document**: type `/` and choose **File from external storage**, also in the *Insert* menu of the toolbar.
- **On a task**: use the cloud button of the *Attachments*.

Tick one or more files, choose how to attach them, then select **Attach**:

- **Link**: the file stays in the storage. Only people with access to it there can open it, so share it there if needed. On Seafile, a NAS and other servers without a web page for each file, the link opens the WebDAV address and asks for a username: prefer a copy for people who have none.
- **Copy**: the file is copied into Looty, up to 50 MB. Everyone who sees the page or the task can read it, and it no longer follows the original. Google documents are copied as PDF, and spreadsheets as Excel.

A file that cannot be copied is attached as a link. Looty remembers your last folder and your last choice in this browser.

## Reconnect or disconnect

**Reconnect**, in *Settings > Connections > External storage*, replaces a password or a token that changed or expired. Looty also offers it when the storage refuses the connection.

**Disconnect** removes the account from Looty and, for Nextcloud, revokes the app password. Links and copies already added stay in place.

For Google Drive, Looty keeps no access. You can remove it from the [connections of your Google account](https://myaccount.google.com/connections).

For now, storages are used from the web and the desktop app.
