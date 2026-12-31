# 0035 - One list of settings, and a theme for the account

Status: accepted (`frontend/app/utils/settingsRegistry.ts`, `backend/src/theme.rs`)

Context: settings had grown to more than thirty pages, named after how they were built. A person looking for "Notion import" or "dark mode" had to open them one by one, and the same setting was linked from several places with addresses written by hand. The theme could be chosen per workspace only, so someone in five workspaces chose it five times.

## One registry

- **Entries, tabs and single settings are declared once**, with their scope, who sees them and the words people use for them. The menu, the search in settings, Ctrl K, the shortcuts from other screens and the redirects read that list.
- **An `id` is also an address.** `/settings/<id>` leads to an entry, a tab or a row, and the old addresses are ids too. E-mails, the Android app and bookmarks hold them: an id is never renamed or reused.
- **The page states its scope** (this device, your account, you in this workspace, the workspace, the instance), and a row says so only when it differs.
- Hiding a setting is not a permission: the server still checks every write.

## Theme levels

- **You in the workspace › your account › the workspace › the instance › built-in.** Theme and accent are resolved separately. The account comes before the workspace because it is a choice the person made; it stays empty until they make one, so nothing changes for existing accounts.
- **The server gives the result** (`appearance` on each workspace) and Android uses it. The website and Android also resolve locally, for an instant change and offline. The three implementations run the same cases (`frontend/tests/fixtures/appearance-cases.json`).
- Light or dark stays apart: it is `users.theme`, while the account's look is `users.look` and `users.accent`.
