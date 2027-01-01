# Publishing a version

Looty has three things to release: the **web app** (server + interface, deployed
together), the **Linux desktop app** and the **Android app**. All release notes live in
[`backend/releases.json`](backend/releases.json), in English and French. They are shown in
the app ("What's new" window after an update, *What's new* page in the workspace menu), they
tell desktop and Android users that a newer version of their app exists, and they become the
text of the GitHub releases.

## The short version

1. Bump the version of what you release (see the table below).
2. Add the matching entry at the top of `backend/releases.json`.
3. Run `node scripts/contributors.mjs --write`: it names the people whose work ships in this version (CI fails if someone is missing).
4. `cargo test` in `backend/` (checks that versions and notes match).
5. Merge into `main`.

The **Release** workflow then does everything else: for each platform whose latest version in
`releases.json` has no tag yet, it builds, creates the tag `<platform>-v<version>` and publishes the GitHub
release with the notes and the files. It starts once the **CI** run of that push on `main` has passed (it does
not run the tests a second time) and publishes exactly the commit CI tested. A release that failed is retried
after the next green CI on `main`, or by hand.

| Platform | Version to bump | Built and published |
|---|---|---|
| web | `backend/Cargo.toml` | Docker images `ghcr.io/untypequicode/looty-{backend,frontend,collaboration}:<version>` (and `:latest`), for amd64 and arm64; the release has `docker-compose.yml` (behind Traefik) and `docker-compose.caddy.yml` with its `Caddyfile` (Caddy included), the same two with the bundled Pocket ID (`docker-compose.pocket-id.yml`, `docker-compose.caddy.pocket-id.yml`, `Caddyfile.pocket-id`, `pocket-id-init.sh`), rendered from `deploy/templates/` with images pinned to that version |
| desktop | `desktop/src-tauri/Cargo.toml` and `desktop/src-tauri/tauri.conf.json` | `.deb` (Debian 12 / Ubuntu 22.04+, install-tested on a clean Debian) and the Windows installer (`*-setup.exe`, unsigned); Nix package pushed to the binary cache for x86_64 and aarch64 |
| android | `versionName` and `versionCode` in `android/app/build.gradle.kts` | APK, signed when the keystore secrets are set (otherwise a debug APK); also the unsigned `fdroid` build, signed and published in Looty's F-Droid repository on the download site (see below)  |

Releasing only one platform is fine: the others are skipped because their tag already exists.
To rebuild a release (for example after fixing CI), run **Release** by hand with
`force` = `web`, `desktop` and/or `android`.

### Writing `releases.json` entries

`"platform"`, `"version"`, `"date"` (YYYY-MM-DD), `"title"` and `"notes"` in `en` and `fr`.
`**bold**` and `` `code` `` are allowed; the English and French lists must have the same number
of items.

`"contributors"` (merged pull requests) and `"thanks"` (issues that led to a change) are written by
`scripts/contributors.mjs`, also in the README. A pull request counts for Android (`android/`, `fastlane/`), desktop
(`desktop/`) and web (everything else, documentation and CI included). Add people to `"thanks"` by hand when their issue
was not linked to a pull request; the script never removes anyone. The maintainer, bots and AI assistants are not listed.
They appear in the GitHub release, in *What's new* and on the website's roadmap. After each release the **Release** workflow
also publishes a new website image; deploying it is up to you (`docker compose pull` then `up -d`).

### The command line client

`looty` (`cli/`) has its own version, outside `releases.json`, like `looty-bridge`: bump `cli/Cargo.toml`, merge, then push the tag
`cli-v<version>`. The **CLI** workflow tests it on Linux and Windows, publishes the archives and the `.deb` files, then writes the version in the
`cli-latest` release, where the one-line install (`site/web/public/cli.sh` and `cli.ps1`) reads it. Publish a first `cli-v*` before the
website that shows this line, and after the web version that has `/api/pages/{page}/markdown`. winget is not
automated: the first submission of a package is made by hand (see `docs/packaging-flathub-winget.md`).

## Where people download the apps

The repository is public, so by default everything comes from **GitHub**: the apps are release assets, the Android
app updates itself from the latest `android-v*` release (checking the SHA-256 digest GitHub publishes), and the apt
repository can live on GitHub Pages (branch `gh-pages`; enable Pages once in the repository settings).

You can also run the optional **Looty download site** (`site/`: a presentation page, downloads, `/latest.json`, apt
repository; one tiny container, see `site/README.md`). When `SITE_URL` and `SITE_UPLOAD_TOKEN` are set, the
**Release** workflow uploads the signed APK, the `.deb`, the Windows installer and the apt repository there too, the
server tells the apps its address (`"site"` in `backend/releases.json`, or `LOOTY_SITE_URL`) and they prefer it to
GitHub. Without them, those steps are skipped and the apt repository goes to GitHub Pages.

The apt repository is signed: run `desktop/scripts/apt-key.sh` once, commit the public key
`desktop/packaging/looty-archive-keyring.gpg` and add the secret `APT_GPG_PRIVATE_KEY` (and `APT_GPG_PASSPHRASE`).

## After a release

- **Server:** pull the new images and restart (`docker compose -f docker-compose.prod.yml pull && docker compose -f docker-compose.prod.yml up -d`),
  or pin a version with `LOOTY_VERSION=<version>` in `.env`. Users see the "What's new"
  window once; open tabs show a *Reload* banner within 10 minutes.
- **Desktop and Android:** once the server runs the new `releases.json`, older apps get an
  update banner (and, on the desktop, a system notification once per version) pointing to
  the download site (or the GitHub release page when no site is set). The Android app can
  download and install the update itself; Debian and Ubuntu users get it with `apt upgrade`.

## One-time repository setup

- **Android signing:** secrets `ANDROID_KEYSTORE_B64` (keystore in base64),
  `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`.
- **Looty F-Droid repository** (`https://<site>/fdroid/repo`, workflow **F-Droid**, run by **Release** after the Android job): a
  repository key *different* from the app key. Create it once and keep it safe (losing it means users must re-add the repository):
  `keytool -genkeypair -keystore fdroid-repo.jks -alias repo -keyalg RSA -keysize 4096 -validity 10000`, then
  `base64 -w0 fdroid-repo.jks | gh secret set FDROID_KEYSTORE_B64` and the secrets `FDROID_KEYSTORE_PASSWORD`,
  `FDROID_KEY_ALIAS`, `FDROID_KEY_PASSWORD`. It also needs `SITE_URL` and `SITE_UPLOAD_TOKEN` (below) and the app key above
  (the repository APK is signed with it, like the direct APK). Without these secrets the step only warns. The repository holds the
  latest version only; the key fingerprint is published at `/fdroid/fingerprint.txt`. Pull requests that touch `android/` run a dry
  run with throwaway keys. See [ADR 0016](docs/adr/0016-android-fdroid-variant-and-repository.md).
- **Nix binary cache (Cachix):** create a cache on [cachix.org](https://app.cachix.org)
  (for example `looty`; names are global, so pick another one if it is taken), then add the repository variable `CACHIX_CACHE` (the cache name)
  and the secret `CACHIX_AUTH_TOKEN` (a write token). The **Nix cache** workflow pushes
  every desktop build of `main` (until the token is set, it still builds and only skips the push). The cache `looty.cachix.org` and its public key
  are already declared in `flake.nix` (`nixConfig`): Nix offers to trust it the first time,
  or pass `--accept-flake-config`.

  **Goal: Nix users on x86_64/aarch64 Linux never compile.** Covered: `looty-desktop`,
  `nix develop` and `nix develop .#desktop`. Not covered: `.#android` (the Android SDK is not
  redistributable).
  - **Pins:** each push on `main` pins `main`, `main-shell-desktop` and `main-shell-default`
    per system (last 3 revisions). Each desktop release pins `release-<version>-<system>`
    forever. Pinned paths are never evicted.
  - **Eviction:** when the cache is full, Cachix deletes the least recently used *unpinned*
    paths (emails at 85 % and 100 %). Plan: free. Usage on 2026-10-20: 277 MiB. Check the
    storage on app.cachix.org now and then; above 80 % of the limit, remove old release pins
    in the cache's *Pins* page (or `cachix pin` with `--keep-revisions`).
  - **Check:** the **Nix cache check** workflow builds the desktop package and the inputs of both dev shells with `--max-jobs 0` (any
    compilation fails it; the shell wrapper itself is never downloaded, `mkShell` forbids it). It runs after each push on `main`, for each desktop release, every
    Monday and by hand. A failure opens one issue labelled `nix-cache`; it is closed by the
    next green run. To fix: run **Nix cache** by hand on `main` (it rebuilds and pushes), then
    **Nix cache check**.
  - A pull request that changes `desktop/` or `flake.lock` fills the cache only once merged,
    so the cache check right after the merge is what covers that short window.

- **Docker images** are public packages of the repository on ghcr.io; nothing to set up
  (the workflow uses `GITHUB_TOKEN`). Make the packages public once in the GitHub package
  settings if you want to pull them without logging in.

## Building by hand

- Docker images: **Docker** workflow (manual run, tags `latest` and `sha-<commit>`), or
  `docker build ./backend` (add `--build-arg WITH_LATEX=0` for an image without TeX Live).
- Desktop: `./desktop/scripts/build-deb.sh`, or `nix build .#looty-desktop`.
- Android: `cd android && ./gradlew assembleDirectRelease` (direct APK) or `./gradlew -Plooty.unsigned assembleFdroidRelease` (F-Droid build, unsigned).

Pushing a tag by hand publishes nothing: releases always go through `releases.json` and the **Release**
workflow (run it by hand with `force` to rebuild one).

## Workflows

| Workflow | Runs on | Does |
|---|---|---|
| **CI** | pull requests and `main` (server code), called by Release when run by hand | backend tests, translations and type check, collaboration server check, browser tests (which build the frontend) |
| **Release** | after a green **CI** run of a push on `main` (does nothing when every version is already tagged), or by hand | everything in this document |
| **Docker** | called by Release, or by hand | multi-arch images on ghcr.io |
| **Desktop** | pull requests touching `desktop/`, called by Release | `.deb` (install-tested) and Windows installer |
| **Android** | pull requests touching `android/`, called by Release | APK |
| **Nix cache** | pull requests and `main` touching `desktop/` or the flake | desktop package and dev shells for x86_64 and aarch64, pushed and pinned in Cachix from `main` |
| **Nix cache check** | after **Nix cache** on `main`, called by Release (when Nix cache did not run on that commit), every Monday, by hand | builds everything from the cache only; opens an issue if something would be compiled |
| **Site** | `site/` changes, tags `site-v*` | site tests and its Docker image |
| **Site sync** | by hand | refills the download site from the latest GitHub releases |
| **Self-host** | changes to `deploy/`, `docker-compose.prod.yml` or a Dockerfile | renders the install templates (Caddy and Traefik), then starts the Caddy stack built from the commit and checks the API, CalDAV discovery, `/collab` and its WebSocket |

## Windows automatic updates

The Windows app updates itself (Tauri updater, free). Setup, once:

1. `cargo tauri signer generate -w updater.key --password ""` (keep the key safe and backed up; never commit it).
2. Put the public key in `plugins.updater.pubkey` of `desktop/src-tauri/tauri.conf.json` and the private key in the repository secret `TAURI_SIGNING_PRIVATE_KEY`.

When that secret exists, the **Desktop** workflow also produces `*-setup.exe.sig`, and **Release** attaches it and replaces `latest.json` on the fixed `updater` release (`https://github.com/untypequicode/looty/releases/download/updater/latest.json`), which the app reads every 6 hours. The first installation still shows Windows' "unknown publisher" warning (no paid code-signing certificate); updates are checked against the key above.

Authenticode signing (to remove "unknown publisher") is prepared but off: see `docs/signpath-application.md` (SignPath Foundation, free for open source, by application). Self-signed certificates do not help SmartScreen.
