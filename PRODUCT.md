# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

The web app (Nuxt, also shipped as the Linux/Windows desktop app), the marketing site (Astro) and the native Android app (Kotlin, Jetpack Compose, Material 3) all share one identity.

## Users

Everyone who organises work, from one person to a large organisation: small and larger professional teams that self-host their tool for tasks, documents and calendar, and also students (Moodle deadlines, LaTeX, Jupyter, group projects), where the product started. The design must read as a professional tool first; study features are one capability among others, not the identity. People use it daily, on desktop and on the phone, sometimes offline.

## Product Purpose

Looty puts tasks, documents and calendar for a person or a small team in one calm place. Free, open source (GPL-3.0) and self-hosted, with offline apps for Android, Linux and Windows. Success: people stop juggling separate tools for their tasks, notes, deadlines and mail.

## Positioning

One self-hosted workspace that joins work tools (boards, collaborative documents, calendar with CalDAV, mail) and study tools (Moodle deadlines, LaTeX, Jupyter notebooks in the browser), with real offline apps and no Google services on Android. Each user connects the apps to their own server.

## Operating Context

- Boards: kanban, list, timeline, calendar views; assignees, labels, priorities, due dates, sub-tasks, per-person validation.
- Documents: live collaborative editing with cursors, LaTeX formulas, diagrams (Mermaid, D2), tables, code, embeds; sharing by link or with chosen people; guests.
- Calendar: events, recurrence, a calendar per board, CalDAV subscriptions and server.
- Mail beside the work; a message becomes a task.
- Projects: small websites, LaTeX and Typst documents, Jupyter notebooks (Pyodide or own server).
- School: Moodle deadlines, courses, messages.
- Teams: roles, read-only members, guests, OIDC single sign-on, activity feed, notifications.
- Android: widget, share target, UnifiedPush, in-app updates; F-Droid distribution.

## Capabilities and Constraints

- English and French interfaces; light and dark themes, both first class.
- Dense, keyboard-friendly app UI (command palette, shortcuts).
- Editor palette of 12 text/highlight colours must keep 4.5:1 contrast in both themes.
- Self-hosted: no third-party font CDNs or trackers at runtime; fonts are bundled.

## Brand Commitments

Name: Looty. Professional by default: credible for a company team of any size. A theme system is wanted: a default Looty theme, per-workspace themes, and per-user customisation per workspace (feasibility to confirm). The user chose a blank slate for the redesign: the current Linear-inspired look (near-black greys, indigo accent, Inter 13px) and the current logo may be replaced entirely.

## Evidence on Hand

- App screenshots in light/dark, EN/FR: `site/web/public/shots/` (board, calendar, doc, home, phone views), built on demo data ("Acme Studio", "Maya Chen").
- No testimonials, customer logos, usage numbers or press. Do not invent any.

## Product Principles

1. Calm over busy: the tool should lower stress around deadlines, not add to it.
2. One place: work and study live side by side, linked (a mail becomes a task, a deadline shows on the calendar).
3. Yours: self-hosted, open source, offline-capable; nothing depends on a vendor.
4. Fast to operate: keyboard and density for daily users, without hostility to newcomers.

## Accessibility & Inclusion

Text contrast at least 4.5:1 in both themes; full keyboard operation; reduced-motion respected.
