# 0038 - Command line client, Markdown route and keyboard navigation

Status: accepted (`cli/`, `backend/src/page_markdown.rs`, `frontend/app/composables/useListNav.ts`, `frontend/app/editor/vim.ts`)

GLOSSARY: *CLI*, *Jeton d'accès*.

Context (issue 665): people who live in a terminal, or keep their hands on the keyboard, want to capture a task or read a page without the browser, and to move through every list the same way.

## The CLI is one more client of the public API

- **A small Rust program in its own folder**, like `bridge/`: its own version and lock file, released by a `cli-v*` tag. It shares no code with the server, only the routes of `openapi.rs`.
- **An access token (ADR 0014), never a password or a session.** The limits people know already apply: read-only, chosen workspaces, expiry, revocation.
- **The token is in a file only its owner can read**, not in the system's keyring: a keyring needs a desktop session on Linux, which a server or a CI job does not have. Same choice as `gh` or `npm` without a keyring.
- **It never guesses when it writes.** An exact title or an id; two matches are an error. `task done` reads the open tasks first, because the route toggles: running it twice must not reopen a task.
- **Requests are tried again only when that is harmless.** Reads, and whole replacements. Creations carry an `id` chosen here, which the instance already recognizes for the offline apps. The toggle of a task is never repeated blindly: the task is read again first. An addition to a page is not repeated at all.
- **Nothing typed or piped is lost**: text that could not be written is kept in a file.
- **`page edit` sends the text it started from** (`expected`), compared by the instance in the same transaction as the write.
- **Titles are printed without control characters**: they are written by other people and must not drive the terminal.
- **TLS uses the system's certificates**, for instances behind a private authority. Redirects are not followed, so the token only goes to the address given.

The program is called `looty`, but the desktop package already installs `/usr/bin/looty`: the Debian and Nix packages of the CLI install `looty-cli`.

## Installed by one line

`curl -fsSL …/cli.sh | sh` and `irm …/cli.ps1 | iex`, served by the website, for the current user and without administrator rights. The same line updates.

- **The version comes from a fixed release, `cli-latest`** (one `version.txt`), as the Windows desktop app does with `updater`. The GitHub API allows 60 requests an hour per address, which a school shares, and "latest" is the web application.
- **On Linux it installs `looty-cli` too.** The desktop entry runs `looty` by name: a `looty` in `~/.local/bin` would open the CLI instead of the application, even if the application is installed later.
- **The checksum guards against a damaged download, not against a compromised release**: it comes from the same place.

## `GET` and `PUT /api/pages/{page}/markdown`

The API only gave a page as HTML, and writing `content` does not reach the collaborative document. The converter and the safe write of MCP clients (ADR 0027) are reused as they are: previous version kept, open editors updated, refusal when replacing would lose an image, an embed or a comment. The history says "via API".

No agreement is asked, unlike for an MCP client, even for a page with a public link: the person runs the command, no model stands in between. This is what the existing `PUT` of the same page already allows.

## Keyboard in lists

`useListNav` moves the **real focus** from row to row instead of drawing a selection of its own. Enter then works without code, screen readers follow, and each theme's focus ring is right. The board keeps its own navigation, in two dimensions.

## Vim

Optional, off by default, saved with the person's preferences, and only downloaded when on. It covers CodeMirror editors (project files, notebooks). Pages use another editor (Tiptap) where Vim's line model does not fit rich blocks: left out. Undo goes through the shared history, so `u` never undoes someone else's typing.

## Left out

A full-screen terminal interface (out of the issue's scope), and publishing to winget: the first submission is made by hand by the owner, as for the desktop application (`docs/packaging-flathub-winget.md`).
