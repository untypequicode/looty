---
name: Looty
description: Tasks, documents and calendar in one calm, self-hosted workspace, dressed by a theme system (ten themes, each in light and dark).
colors:
  nocturne-bg: "#0c0d10"
  nocturne-sidebar: "#0f1014"
  nocturne-panel: "#121318"
  nocturne-card: "#14151a"
  nocturne-elevated: "#15161b"
  nocturne-text: "#edeef2"
  nocturne-text-2: "#a3a6b3"
  nocturne-text-3: "#7e818e"
  nocturne-text-4: "#565967"
  looty-indigo: "#4b4fe3"
  looty-indigo-hover: "#5a5eea"
  looty-indigo-text: "#a3a7ff"
  text-on-accent: "#ffffff"
  nocturne-light-bg: "#fbfbfc"
  nocturne-light-sidebar: "#f4f5f7"
  nocturne-light-text: "#16171c"
  nocturne-light-text-2: "#555865"
  nocturne-light-border: "#e3e4ea"
  looty-indigo-light-text: "#3d41d0"
  state-green: "#4cb782"
  state-yellow: "#f2c94c"
  state-orange: "#f2994a"
  state-red: "#eb5757"
  state-blue: "#4ea7fc"
typography:
  display:
    fontFamily: "'Inter Variable', 'Inter Display', 'Inter', -apple-system, sans-serif"
    fontSize: "24px"
    fontWeight: 600
    letterSpacing: "-0.02em"
  title:
    fontFamily: "'Inter Variable', 'Inter Display', 'Inter', -apple-system, sans-serif"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: 1.35
    letterSpacing: "-0.018em"
  body:
    fontFamily: "'Inter Variable', 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
    letterSpacing: "-0.003em"
    fontFeature: "'cv11', 'ss01', 'ss03'"
  label:
    fontFamily: "'Inter Variable', 'Inter', -apple-system, sans-serif"
    fontSize: "12px"
    fontWeight: 500
  chip:
    fontFamily: "'Inter Variable', 'Inter', -apple-system, sans-serif"
    fontSize: "11.5px"
    fontWeight: 500
  mono:
    fontFamily: "'JetBrains Mono Variable', 'JetBrains Mono', 'SF Mono', ui-monospace, Menlo, monospace"
    fontSize: "12px"
rounded:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
  xl: "16px"
  full: "9999px"
spacing:
  sidebar-w: "244px"
  header-h: "46px"
components:
  button-primary:
    backgroundColor: "{colors.looty-indigo}"
    textColor: "{colors.text-on-accent}"
    rounded: "{rounded.sm}"
    height: "30px"
    padding: "0 12px"
  button-primary-hover:
    backgroundColor: "{colors.looty-indigo-hover}"
  button-secondary:
    backgroundColor: "{colors.nocturne-elevated}"
    textColor: "{colors.nocturne-text}"
    rounded: "{rounded.sm}"
    height: "30px"
    padding: "0 12px"
  button-ghost:
    textColor: "{colors.nocturne-text-2}"
    rounded: "{rounded.sm}"
    height: "30px"
    padding: "0 12px"
  input:
    backgroundColor: "#17181d"
    textColor: "{colors.nocturne-text}"
    rounded: "{rounded.sm}"
    height: "32px"
    padding: "0 10px"
  card:
    backgroundColor: "{colors.nocturne-card}"
    textColor: "{colors.nocturne-text}"
    rounded: "{rounded.md}"
    padding: "10px 11px 9px"
  chip:
    textColor: "{colors.nocturne-text-2}"
    typography: "{typography.chip}"
    rounded: "{rounded.xs}"
    height: "20px"
    padding: "0 6px"
  chip-label:
    rounded: "{rounded.full}"
---

# Design System: Looty

## Overview

**Creative North Star: "One Workbench, Many Cloths"**

Looty is one product with one layout, one navigation and one set of controls, dressed by interchangeable themes. The frontmatter above records **Nocturne**, the built-in theme (dark is the reference on `:root`, light under `html.light`). Every other theme is a set of overrides of the same token contract, written in `frontend/app/assets/css/themes.css` (Graphite and the accent colours) and `frontend/app/assets/css/themes/<id>.css` (the eight characterful themes), plus `themes/screens/{calendar,mail,doc}.css` for the rules the ten themes share on those screens. A theme changes the cloth, never the workbench: type, palette, radii and density, one signature, one short motion and its loading indicator. Nothing else.

The base is a dense, quiet professional tool: 13px body text, 30px controls, flat surfaces separated by hairline borders and tonal steps, a single accent reserved for action, selection and focus. Character comes from the theme layer and stays on hook classes that every theme shares (cards, chips, column headers, sidebar items, page header, prose headings and callouts, spinner, skeleton).

**Key Characteristics:**
- Ten themes, each shipped in light and dark: `nocturne` (built-in), `sumi`, `grille`, `metro`, `cocon`, `riso`, `surligneur`, `departs`, `tampon`, `graphite`.
- An accent override (`data-accent`) sits on top of any theme; `theme` keeps the theme's own accent.
- Resolution, nearest wins: the person in the workspace › the person's account › the workspace › the instance (env defaults) › built-in (`nocturne`, `indigo`, mode `system`).
- Fonts are self-hosted (`@fontsource`) and loaded only when their theme is shown.
- Motion only answers a real action, ≤ ~400 ms, off under `prefers-reduced-motion`.
- The logo is fixed and never follows the theme.

### How the theme system works

- **Selectors on `<html>`** (set by `composables/useTheme.ts`): class `light` or `dark` (mode), `data-look="<theme id>"` (always set, `nocturne` included), `data-accent="<accent id>"` (absent when the accent is `theme`). The last look and accent are cached in `localStorage` (`looty.look`, `looty.accent`, `looty.theme` for the mode) to avoid a flash on load.
- **Ids** live in two lists that must stay identical and in the same order: `frontend/app/utils/appearance.ts` (`THEMES`, `ACCENTS`) and `backend/src/theme.rs` (`THEMES`, `ACCENTS`, `MODES`). The server only stores and validates ids (`workspaces.theme`, `workspaces.accent`, member prefs keys `theme` / `accent`); an unknown env value for `LOOTY_DEFAULT_THEME`, `LOOTY_DEFAULT_ACCENT` or `LOOTY_DEFAULT_THEME_MODE` is logged and falls back, it never blocks startup. An unknown id on the client is ignored and resolution moves to the next level.
- **Theme blocks** are written per mode: `:root:not(.light)[data-look='<id>'] { … }` and `:root.light[data-look='<id>'] { … }`, plus an optional `:root[data-look='<id>'] { … }` for what both modes share (fonts, radii, sizes, easing, durations).
- **Load order** (`frontend/nuxt.config.ts` `css`): `tokens.css`, `themes.css`, `themes/<id>.css` ×8, `themes/screens/calendar.css`, `mail.css`, `doc.css`, `overrides.css`, `loading.css`, `base.css`, `prose.css`. A new theme file must be added to that list.
- **Per-screen files** (`themes/screens/*.css`): one file per screen that has a mock-up (Calendar, Mail, Document). Common rules come first (event cards bordered in their colour, one-line all-day chips, neutral list selection), then each theme's own touch below, on `:root[data-look]` selectors. Tokens only, no literal colour. The other screens (board, list, home, tasks) are styled in each theme's own file.
- **Fonts**: `frontend/app/utils/themeFonts.ts` maps each id to dynamic `@fontsource` imports, loaded once when `data-look` is applied; a network failure leaves the fallback stack. Variable families are named `<Name> Variable` in the `--font*` stacks.
- **Picker**: `components/settings/AppearancePicker.vue` shows each theme as a light/dark split preview (`PREVIEW` map: bg, surface, text, accent per mode) and the accents as swatches (`ACCENT_SWATCH` in `appearance.ts`). Names come from i18n `appearance.themes.<id>` and `appearance.accents.<id>` in `frontend/app/i18n/{fr,en}-settings.ts`.

### Adding or changing a theme

1. Add the id to `THEMES` in both `appearance.ts` and `theme.rs` (same order).
2. Create `frontend/app/assets/css/themes/<id>.css` with a header comment (concept, fonts, own tokens), a dark block, a light block and a shared block. Redefine the whole token contract below for both modes; theme-identity colours get theme-own tokens `--<id>-*`.
3. Add the file to `css` in `nuxt.config.ts`, its fonts to `themeFonts.ts` (and `package.json`), its preview to `PREVIEW`, its names to both i18n files.
4. Add its spinner and skeleton to `loading.css`, with a reduced-motion fallback that stays visible.
5. Write at most one signature and one motion, on existing hook classes only. If the theme redefines `--dur-*`, zero them again in its own `@media (prefers-reduced-motion: reduce)` block (as Grille and Métro do).
6. Check contrast: `--text`, `--text-2` and `--text-on-accent` on their backgrounds ≥ 4.5:1 in both modes.

## Colors

Each theme is a neutral surface ramp, a text ramp, one accent and the shared state hues; Nocturne's values are the frontmatter, other themes' values are in their files.

### Primary
- **Looty Indigo** (`looty-indigo`): Nocturne's accent and the default instance accent; also the logo tile colour. Primary buttons, checked boxes, focus ring (`--border-focus`, 60% dark / 50% light), selection tint (`--bg-selected`), links and accent text (`--accent-text`).

### Neutral
- **Ink Surfaces** (`nocturne-bg` → `nocturne-elevated`): app background, sidebar, panels, cards and popovers step up in small tonal increments; hover and active states are translucent cool-white veils (`rgba(200,210,255,.05/.08)`).
- **Text ramp** (`nocturne-text` → `nocturne-text-4`): primary, secondary, tertiary, disabled/placeholder.
- **Light mode**: near-white paper (`nocturne-light-bg`) with white cards and solid hairline borders (`nocturne-light-border`).

### The token contract (every theme defines all of these, in both modes)
- Surfaces: `--bg`, `--bg-sidebar`, `--bg-elevated`, `--bg-panel`, `--bg-input`, `--bg-hover`, `--bg-active`, `--bg-selected`, `--bg-overlay`, `--bg-card`, `--bg-card-hover`, `--bg-column`, `--bg-code`.
- Borders: `--border`, `--border-strong`, `--border-focus`.
- Text: `--text`, `--text-2`, `--text-3`, `--text-4`, `--text-on-accent`.
- Accent: `--accent`, `--accent-hover`, `--accent-soft`, `--accent-text`; selection `--selection-bg`, `--selection-bg-inactive`, `--selection-text`.
- States: `--green`, `--green-soft`, `--yellow`, `--orange`, `--red`, `--red-soft`, `--blue`, `--purple`; priorities `--prio-urgent/high/medium/low`; data hues `--viz-blue/-orange/-teal/-violet`.
- Depth: `--shadow-sm/-md/-lg/-card/-drag`.
- Optional in a theme: `--r-*`, `--font`, `--font-display`, `--font-mono`, `--fs-*`, `--ease`, `--ease-out`, `--dur-fast`, `--dur`, `--dur-slow` (inherited from Nocturne when absent).
- Content palette `--pal-*` / `--pal-*-bg` (editor text and highlight colours) is user content: defined once in `tokens.css`, not themed.

### Accents (`data-accent`)
Each accent overrides `--accent`, `--accent-hover`, `--accent-soft`, `--accent-text`, `--text-on-accent`, `--border-focus`, `--bg-selected`, `--selection-bg`, per mode. Ids and names (FR / EN): `theme` (Couleur du thème / Theme colour), `indigo` (Looty indigo, #4b4fe3, white text), `orange` (#ff5a1f, dark text), `bleu` (Bleu / Blue, #1f5bff, white text), `vert` (Vert / Green, #12a36a, dark text), `jaune` (Jaune / Yellow, #ffd60a, dark text), `noir` (Noir / Black: #111111 in light, near-white #edeef2 in dark so it stays visible).

### Named Rules
**The Identity Token Rule.** A colour that *is* the theme (Sumi's seal, Riso's plate, Métro's lines, Départs' amber, Tampon's carbon) lives in a theme-own token (`--sumi-seal`, `--riso-plate`, `--metro-l1..4`, `--dep-amber`, `--tampon-carbon`…) and never in `--accent`, so it survives an accent override.

**The Tokens-Only Rule.** Components use tokens, never literal UI colours. Literal colours are allowed only for user content (`--pal-*`, slide/canvas/calendar content, reader page themes) and for previews of other themes or modes. CI enforces it: `node scripts/check-colors.mjs` fails on any hex, `rgb(`, `rgba(`, `hsl(` or `hsla(` literal (fallbacks in `var(--x, #fff)` included) in a `.vue`, `.ts` or `.css` file under `frontend/app`, except `assets/css/themes/` (subfolders too), `tokens.css`, `themes.css`, `overrides.css`, `loading.css` and the allow-list `scripts/check-colors.allow.json`. Each allow-list entry is a file, an optional line regex (`match`) and a mandatory `reason`; prefer a token over a new entry, and add an entry only for user palettes, exports, the fixed-dark stage, drawing defaults and editor syntax themes.

**The 4.5 Rule.** `--text`, `--text-2` and `--text-on-accent` reach at least 4.5:1 on their background in every theme and mode, and each accent's `--text-on-accent` on that accent. Measured on the current files: lowest `--text-2` 5.69:1 (Cocon light), lowest `--text-on-accent` 5.07:1 (Cocon light).

**The No-Lavender Rule.** No violet or lavender in a theme's surfaces, accent or identity colours. The semantic `--purple`, the data hue `--viz-violet` and the `--pal-purple` / `--pal-indigo` content colours are exempt; a theme may remap them (Sumi turns `--viz-violet` pink).

## Typography

**Display Font:** per theme (`--font-display`); Nocturne uses Inter.
**Body Font:** per theme (`--font`); Nocturne uses Inter Variable with `cv11`, `ss01`, `ss03`.
**Label/Mono Font:** per theme (`--font-mono`); Nocturne uses JetBrains Mono.

**Character:** a small, dense UI scale shared by all themes; themes swap families (and occasionally `--fs-md`, e.g. Cocon 13.5px) but keep the scale.

### Hierarchy
- **Display** (600, 22–28px, −0.02em, `--font-display`): page titles (settings, login, home hero, shared, doc titles).
- **Title** (600, 22px, 1.35, −0.018em): task panel title.
- **Body** (400, `--fs-md` 13px, 1.5): everything else.
- **Label** (500, `--fs-sm` 12px): field labels, picker names, small buttons.
- **Chip** (500, 11.5px): card metadata chips.
- Scale tokens: `--fs-xs` 11, `--fs-sm` 12, `--fs-md` 13, `--fs-lg` 14, `--fs-xl` 16px.

### Named Rules
**The Display-Hook Rule.** Theme typography reaches the UI through `--font-display` and through the shared hooks (column names, prose headings, chips, counts), never by restyling individual pages.

## Layout

Fixed app frame identical in every theme: sidebar `--sidebar-w` 244px, page header `--header-h` 46px, safe-area insets `--safe-top` / `--safe-bottom`. Controls: buttons 22 / 26 / 30 / 36px (xs/sm/md/lg), inputs 28 / 32 / 38px. Cards pad 10–11px (12px on touch). Scrolling pages use `.page-body` with one of two centred widths, `.page-read` (760px: feeds, text) or `.page-list` (1040px: lists, cards), and put search and filters in a `.page-bar` at the top; boards, the calendar, mail and My tasks take the full width. The page header adapts to its own width: secondary buttons shrink to their icon (`ph-keep` keeps a label that is a value), the title and the primary action never leave the screen. A theme may tune density through radii and font size only; it does not move, hide or add navigation or controls.

## Elevation & Depth

Hybrid and quiet: surfaces are flat tonal steps; cards carry a 1px ring plus a faint drop (`--shadow-card`), menus and dialogs a soft lift (`--shadow-md` / `--shadow-lg`), dragged cards the strongest (`--shadow-drag`). Shadows are always paired with a border ring. Themes may flatten them (Riso dark `--shadow-card` is the ring alone; Surligneur light drops `--shadow-sm`).

### Named Rules
**The Flat Identity Rule.** No decorative gradients. Gradients appear only as functional fills: skeleton shimmer, Riso's offset plate and Surligneur's highlighter stroke.

## Shapes

Gently rounded by default (Nocturne `--r-xs` 4 → `--r-xl` 16px, pills at `--r-full`). Label chips are pills, metadata chips are near-square. Each theme sets its own corner temperament: Grille 2/2/3px, Sumi, Surligneur, Départs and Tampon 3/4/6px, Riso 5/7/10px, Métro 6/8/10px, Cocon 8/12/16px (`--r-sm/md/lg`).

### Named Rules
**The No-Stripe Rule.** No coloured side stripe on a rounded box; emphasis uses a full ring, a fill or the theme's signature.

## Components

### Buttons
- **Shape:** gently rounded (`--r-sm`), 1px transparent border.
- **Primary:** accent fill, `--text-on-accent`, faint inner highlight; hover `--accent-hover`. Sumi and Tampon paint it with their identity colour, flat.
- **Secondary:** elevated surface, `--border-strong`, `--shadow-sm`. **Ghost:** `--text-2`, hover veil. **Subtle:** hover-veil fill. **Danger:** red-soft fill, solid red on hover.
- **Press:** scale 0.98 over `--dur-fast`; disabled at 50% opacity.

### Inputs / Fields
- **Style:** `--bg-input`, `--border-strong`, `--r-sm`, 10px side padding.
- **Focus:** border to `--border-focus` plus a 3px `--accent-soft` halo. **Error:** red border.

### Chips
- **Style:** 20px tall, 1px `--border`, `--text-2`; label chips are pills with a coloured dot.
- **State:** `.overdue` red, `.soon` orange, `.complete` green; due chips carry `data-weekday` / `data-day` for themes that rebuild the date.

### Cards
- **Corner Style:** `--r-md`. **Background:** `--bg-card`, `--shadow-card`. **Focused:** each theme restyles `.card.focused`.

### Navigation
- Sidebar items (`.sb-item`, `.sb-icon`, `.sb-label`, `.sb-badge`, `.sb-section-title`); active item on `--bg-active`. Themes whose sidebar stays dark in light mode (Riso, Départs, Métro, Tampon) re-declare text, border and accent tokens on `.sidebar`.
- The sidebar stays short: the daily screens, then a **Tools** drawer (`.sb-tools`) for the rest, which carries the unread total while closed. A new screen goes to Tools (`main` in `useNavDefs.ts` puts it in the bar). Its footer has one labelled entry, Settings, then the notepad and the help menu. Accounts created before this layout keep the old sidebar (`sidebarV: 1` in the account preferences) until they switch.

### Arrival
- Nobody is stopped by a question. Creating a workspace leads to `/w/<id>/start` (uses for the first one, then import, empty or template), and each choice can be skipped. Someone who joins lands on the home page.
- A task row on the home page is a link with two buttons: the circle ticks (`TaskQuickCheck`), the date postpones (`TaskQuickDue`). Both act in place and offer Undo in the toast. My tasks uses the same circle.
- `HomeStepsCard` lists actions to do once ("Getting started", "Finish the setup"). At most five, each leads to the real screen, and the card can be hidden for good.
- An empty screen says what goes there and offers one action, only to people whose role allows it (`AppCreateButton` also works while reading).

### Tabs
The top tab bar (`.tabbar-top`, `.tab`, `.tab.active`, `.tab.side` for the split pane, `.tab-close`) keeps the same markup everywhere; each theme gives it its own shape: Nocturne a segmented control (raised active tab, radius `--r-md`), Graphite a thin rule under the active tab, Sumi a vermilion top rule (blue for the side pane), Grille a ruled band with the active tab filled in the accent (black for the side pane), Métro a 3px line-coloured underline (round close buttons), Cocon pill tabs (white, accent ring for the side pane), Riso ink tabs (pink ring for the side pane), Surligneur a plain title with a highlighter stroke behind the active one (pink for the side pane), Départs flap cells (amber when active, dark amber-outlined for the side pane), Tampon tickets (dotted when inactive, solid and slightly tilted when active, dashed red for the side pane).

### Presence and calls
The people online sit on their own row above the sidebar footer buttons (up to eight avatars, then a `+N` counter that opens the full list), so they never overlap the buttons in the 244px footer. A call has three displays, styled with tokens only and never restyled by a theme: the **call view** (`CallView.vue`, `.cw-*`) covers the content area with equal 16:9 tiles on `--bg-card`, or one large tile and a strip; the **thumbnail** (`CallMini.vue`, `.cm`) floats in a corner; the **pill** is the thumbnail without video. Controls (`.cc`) are the same in all three: 48px in the call view, 32px elsewhere (40px on touch), off states on `--red-soft`, hang up on `--red` with a `--bg` icon. Who speaks gets a 2px accent ring, not animated.

### Loading
`UiSpinner` (`.spinner`) and `.skeleton`: each theme has its own indicator in `loading.css`; without a rule it is the spinning ring (Graphite). Under reduced motion every indicator stops but stays visible.

### Theme hooks
Signatures may only target: `.card` (`.focused`, `.done`, `.card-title`, `.card-avatars .validated`), `.card-check` (`.on`, `.partial`, `.wont`), `.chip` (`.label`, `.soon`, `.overdue`, `.complete`, `.due`), `.col`, `.col-head`, `.col-name`, `.col-count`, `.lv-head`, `.lv-count`, `.lv-row`, `.lv-label`, `.lv-due`, `.status.done/.partial`, sidebar hooks, `.ph` (page header), `.btn-*`, `.prose h1–h3`, `.prose .callout`, `.spinner`, `.skeleton`. Count animations rely on `:key="col.tasks.length"` in `Kanban.vue` / `ListView.vue`.

### Brand mark
The logo is fixed and theme-independent: it never takes theme colours or fonts. The approved mark is an asterisk of five rounded strokes (top stroke #C9CCFF, the others white) on a flat #4B4FE3 tile, `rx` 116 on 512. Its colour equals the `indigo` accent.

### The themes

Each entry: id, names FR / EN, palette essentials (dark → light), fonts, signature, motion, loading.

- **`nocturne`, Nocturne / Nocturne** (built-in). Cool ink surfaces, indigo accent; values in the frontmatter. Inter + JetBrains Mono. Motion: the checkbox fills from the centre on completion (`nocturne-fill`, 260 ms, on `:focus` after the click only). Loading: the status ring fills then empties.
- **`sumi`, Sumi / Sumi**. Japanese paper diary: warm ink #161614 → paper #f8f8f5; a single vermilion `--sumi-seal` (#ff7f66 → #c0391f) for action, overdue and validation; module tints `--sumi-ink-blue`, `--sumi-moss`, `--sumi-ochre`. Zen Old Mincho (titles), Zen Kaku Gothic New (UI), DM Mono (dates, counts); radii 3/4/6. Signature: diary date block on due chips (weekday small in mono, day large in mincho), seals for validation, one tint per module icon in the sidebar, flat vermilion primary. Motion: the seal presses in (`sumi-seal-press`, 240 ms) when a box is checked. Loading: a breathing vermilion seal; slower skeleton (2 s).
- **`grille`, Grille / Grid**. 1960s Swiss identity manual: pure greys #0c0c0c → #ffffff, accent orange #ff5a1f with near-black text. Geist + Geist Mono; radii 2/2/3. Signature: the page header band is filled with the accent; column headers show a large count under a 2px rule; focused card gets a solid black rule, no colour. Motion: the count ticks in (`grille-tick`, 180 ms). Loading: three squares lighting in turn; blinking skeleton.
- **`metro`, Métro / Metro**. Enamel subway map: navy #0e1729 with amber accent #f5a524 → porcelain #f3f5f8 with navy accent and a navy sidebar (amber inside it). Line colours `--metro-l1..4` (red #d93a40, blue #2f6ae8, amber #f5a524, green #25a866). Overpass + Overpass Mono; radii 6/8/10. Signature: roundel on the active sidebar item and labels, column counts as filled line badges, list rows read as stations on a vertical line. Motion: a station fills on completion (`metro-station`, 260 ms, click only). Loading: a dot travels along a line.
- **`cocon`, Cocon / Cocoon**. Soft and welcoming: warm grey #191817 → #eeedea, white cards, green accent #3dd47a → #0f7f45. Figtree throughout; radii 8/12/16, `--fs-md` 13.5px. Signature: accent-ringed checkboxes that fill; the active nav item is a white pill with a soft shadow; chips stay neutral, only overdue is red; accent only on what can be touched. Motion: soft press (scale 0.94 with a slight rebound) on buttons and checkboxes. Loading: a breathing dot; soft-pulse skeleton.
- **`riso`, Riso / Riso**. Risograph poster: flat federal-blue sidebar (#1e3577 → #2b4c9b) with paper text, fluorescent pink accent `--riso-pink` (#ff4fa3 → #ff3f98), yellow plate `--riso-plate` (#ffe24a, multiply in light). Schibsted Grotesk (UI), Bricolage Grotesque (display), JetBrains Mono; radii 5/7/10. Signature: blue column and document titles, pink counts, the focused card and due-soon chips get a yellow plate printed slightly off-register, overdue is flat pink, callouts are a yellow overprint. Motion: the plate slides into register on card focus (`riso-register`, 300 ms). Loading: two ink discs drift apart and realign.
- **`surligneur`, Surligneur / Highlighter**. Annotated course notes: cold white paper #fbfbfd with black ink accent → #151618 with yellow accent #f1e35c. State is carried only by translucent highlighters `--hl-yellow` (soon, active entry, selection), `--hl-pink` (overdue), `--hl-green` (done), `--hl-blue` (info). IBM Plex Sans (UI), Newsreader italic (display), IBM Plex Mono; radii 3/4/6. Signature: an irregular highlighter stroke behind text that follows line breaks; done titles highlighted green, not struck; column and group titles in italic serif; callouts become a highlighted sentence without a box. Motion: the stroke draws left to right (`hl-draw`, 350 ms). Loading: a stroke draws then fades.
- **`departs`, Départs / Departures**. Split-flap station board: matte black #0e0f11 → white enamel #ecece8 with a sidebar that stays black; light accent is ink black with amber text. Identity `--dep-amber` (#ffb21e, soon), `--dep-red` (#ff5545 → #c42a1c, overdue), `--dep-cell`. Archivo (UI), Big Shoulders Display (display), JetBrains Mono; radii 3/4/6. Signature: titles, column headers and dates in condensed capitals; counts and dates as flap cells with a midline. Motion: the date flips (`dep-flap`). Loading: a flap cell cycling L-O-O-T-Y; blinking skeleton.
- **`tampon`, Tampon / Stamp**. 1960s airline ticket book: navy sidebar, white coupons (#0a1020 → #f5f6fa), red `--tampon-red` (#ff6e74 → #d2252c) for action and cancelled, carbon blue `--tampon-carbon` (#9db6ff → #1f3e9c) for every digit. Familjen Grotesk (UI, spaced caps), Courier Prime (dates, counts); radii 3/4/6. Signature: capital column heads, carbon digits, done / cancelled as a tilted stamp frame instead of a filled dot, red primary. Motion: the stamp lands (`tampon-land`, 220 ms) on check. Loading: a stamp drops, lifts, drops.
- **`graphite`, Graphite / Graphite**. Neutral fallback: zinc greys #0e0e10 → #ffffff, blue accent #2563eb. Inter + JetBrains Mono, Nocturne radii. No signature, no motion; default spinning ring.

## Do's and Don'ts

### Do:
- **Do** ship every theme in light AND dark, redefining the full token contract in both.
- **Do** keep layout, navigation and controls identical across themes; a theme changes type, palette, radii/density, one signature and one short motion.
- **Do** put theme-identity colours in `--<id>-*` tokens and reference them from signatures and loaders (with a fallback, e.g. `var(--sumi-seal, var(--accent))`).
- **Do** animate only on a real action (click, completion, focus, value change), ≤ ~400 ms, and disable it under `prefers-reduced-motion`; trigger completion motion on `:focus` after the click, never on render of already-done items.
- **Do** keep text, secondary text and text-on-accent at ≥ 4.5:1 in every theme and mode.
- **Do** self-host theme fonts through `@fontsource` and `themeFonts.ts`.
- **Do** keep `appearance.ts` and `theme.rs` id lists identical.

### Don't:
- **Don't** hardcode UI colours in components; `--pal-*` and user content are the only exceptions.
- **Don't** use violet or lavender for a theme's surfaces, accent or identity.
- **Don't** add decorative gradients or side-stripe accents on rounded boxes.
- **Don't** animate on scroll or on the render of existing items.
- **Don't** let the logo follow the theme; only the wordmark may take `--font-display`.
- **Don't** add, move or hide controls or navigation inside a theme file.
