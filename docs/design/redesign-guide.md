# Redesign guide

How to bring any screen of Looty (web app, presentation site, Android app) to the approved design. Every redesign issue points here. Read this file whole before you start an issue.

## The reference

- `docs/design/simulator.html`: the approved mock-up. Open it in a browser. It is one file with a theme picker, light and dark, six app pages, two Android screens and the full site.
  - The app screens are drawn by the JS functions `side` (sidebar), `pHome`, `pBoard`, `pList` (My tasks), `pDoc`, `pCal`, `pMail`. Their styles are under the `/* PAGES */` comment and the shared preview structure (`.app`, `.side`, `.tb`, `.views`, `.bar`, `.pill`, `.board`, `.col`, `.card`…).
  - The Android screens are `phone` (My tasks) and `phoneCal` (Agenda).
  - The site is drawn by `sHome`, `sFeatures`, `sThemes`, `sTheme`, `snav` and `foot`.
  - Each theme is a CSS class in the mock-up. Mock-up class → real theme id:

    | Mock-up class | Theme id |
    |---|---|
    | `actuel` | `nocturne` |
    | `agenda` | `sumi` |
    | `ident` | `grille` |
    | `metro` | `metro` |
    | `warm` | `cocon` |
    | `riso` | `riso` |
    | `poly` | `surligneur` |
    | `dep` | `departs` |
    | `coup` | `tampon` |
    | `neutre` | `graphite` |
- `DESIGN.md`: the theme system, the token contract and the rules. `PRODUCT.md`: who Looty is for.
- Already redesigned, reuse their patterns and class names:
  - `frontend/app/components/home/Dashboard.vue` (`.sim`, `.greet`, `.spanel`, `.spanel-h`, `.srow`, `.stime`, `.smeta`, `.sempty`);
  - `components/app/Sidebar.vue`, `components/app/PageHeader.vue`, `components/app/LogoMark.vue`, `components/ui/Segmented.vue`;
  - `components/board/*`;
  - `pages/w/[ws]/calendar.vue`, `pages/w/[ws]/doc/[page].vue`, `pages/w/[ws]/mail.vue`, `assets/css/prose.css`.

## The design grammar (apply everywhere)

- **Surfaces**: a calm card is `background: var(--bg-card)`, `border: 1px solid var(--border)`, `border-radius: var(--r-md)` and `box-shadow: var(--shadow-card)`. Never nest cards.
- **Panel header**: a lucide icon in `--text-2`, then the title in `--font-display` 16px/600, then a quiet link on the right (`--fs-sm`, `--text-2`, arrow icon).
- **Rows**: hairline rows (`border-top: 1px solid var(--border)`), 10px vertical and 16px side padding, `--fs-md`. Meta on the right in `--text-2`. Times, counts and ids in `--font-mono`.
- **Page titles**: once per screen. A list page has its title in the header (`AppPageHeader heading`), not repeated in the content; an item (document, training) or a settings section shows its own title large, in `--font-display`, with quiet meta in `--text-2` below. One primary action per screen.
- **States**: designed empty states (short sentence plus the action), loading skeletons (`.skeleton`, themed by `loading.css`), and error, disabled and focus states.
- **Banned**:
  - hero-metric tiles (big number + small label + icon) as page structure;
  - eyebrow or kicker labels above headings;
  - side-stripe accents on rounded boxes (use a full border, a tint or a leading icon);
  - gradient text, decorative gradients, glass for decoration;
  - emoji standing in for icons (use `lucide-vue-next`);
  - violet or lavender in theme colours.
- **Tokens only** in components:
  - surfaces: `--bg`, `--bg-card`, `--bg-elevated`, `--bg-hover`, `--bg-active`;
  - text: `--text`, `--text-2`, `--text-3`;
  - lines: `--border`, `--border-strong`;
  - accent: `--accent`, `--accent-soft`, `--accent-text`, `--text-on-accent`;
  - states: `--red`, `--green`, `--orange`, `--yellow`, `--blue`;
  - type: `--font`, `--font-display`, `--font-mono`, `--fs-*`;
  - shape and motion: `--r-*`, `--shadow-*`, `--dur*`, `--ease*`.

  Never use a hex or rgb literal for UI chrome. User content palettes (`--pal-*`, label and calendar colours chosen by people) stay as they are.
- **Themes**: a theme only changes tokens, fonts, one signature and one short motion. Layout, navigation and controls are the same in every theme. Theme-specific rules live in `frontend/app/assets/css/themes/<id>.css` and target the stable class names that components expose. When you redesign a component, give its meaningful parts stable class names and list them in your pull request.
- **Motion**: only on real actions, at most 400 ms, never on scroll or when existing items render, and off under `prefers-reduced-motion`.
- **Contrast**: text, secondary text and text on the accent stay at 4.5:1 or more, in light and dark.
- **Skills**: for app screens use the `impeccable` skill (Operate mode). For public or first-impression pages (sign-in, setup, public share pages, the site) also use `taste-skill:design-taste-frontend`. Screens the mock-up does not show follow the same grammar and each theme's art direction.

## How to work on an issue

1. Read the issue, this guide, `DESIGN.md` and the mock-up functions it names.
2. Branch from an up-to-date `main`.
3. Keep every feature working. Restyle, and restructure the layout where it serves the design.
4. Check:
   - web: `cd frontend && npm run typecheck && npm test && npx nuxi build`, then `node scripts/check-i18n.mjs` (FR and EN keys) and `node scripts/check-colors.mjs` (no hardcoded colour: use `var(--bg)`, `var(--text)`, `var(--accent)`…; a legitimate literal such as a user palette or an export goes in `scripts/check-colors.allow.json` with a reason; theme CSS under `assets/css/themes/` is exempt);
   - Android: `nix develop .#android --command bash -c 'cd android && ./gradlew testDirectDebugUnitTest assembleDirectDebug'`;
   - site: `cd site/web && npm run build && node scripts/check-seo.mjs`.
5. **Look at it.** Run a local demo instance and compare with the mock-up, in at least Nocturne dark, Sumi light and Départs dark:
   - Postgres: `docker run -d --name looty-dev-pg -e POSTGRES_DB=looty_db -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -p 127.0.0.1:55432:5432 postgres:18-alpine`
   - backend, from `backend/`: `nix develop ..#default --command bash -c 'DATABASE_URL=postgres://postgres:postgres@127.0.0.1:55432/looty_db LOOTY_DEMO=true PORT=8090 BASE_URL=http://localhost:3300 cargo run'`
   - web, from `frontend/`: `BACKEND_URL=http://127.0.0.1:8090 npx nuxi dev --port 3300`
   - Open `http://localhost:3300`, pick a demo character, then switch themes in Settings → Appearance & comfort.
6. Open a pull request whose body says `Closes #<issue>` and lists the class names exposed for themes. Bump the version and add release notes only if you ship a release (see `RELEASING.md`).
