---
title: "Themes"
seoTitle: "Looty themes: ten light and dark themes and accents"
description: "Choose among ten Looty themes in light and dark, with accent colours, and see how the instance, the workspace and each person pick the one that applies."
---

Looty comes with **ten themes**, each in a light and a dark version: Nocturne (the default), Sumi, Grid, Metro, Cocoon, Riso, Highlighter, Departures, Stamp and Graphite. A theme changes typography, colours, density and one small gesture (a seal, a stamp, a flipping date); screens, shortcuts and controls stay the same. See them on the [theme gallery](/themes/).

On top of the theme you can pick an **accent colour**: the theme's own colour, Looty indigo, orange, blue, green, yellow or black.

## Who chooses what

The closest choice wins:

1. **You**, in your preferences (Appearance), for the workspace you are in. Other members keep their own.
2. **The workspace**: an admin sets the theme and colour offered to every member from the workspace settings.
3. **The instance**: the person who hosts Looty sets the default for everyone with `LOOTY_DEFAULT_THEME` and `LOOTY_DEFAULT_ACCENT`.
4. Without any choice, **Nocturne** with the Looty indigo accent.

Light or dark follows the device (`system`) until the person chooses. The host can change that starting point with `LOOTY_DEFAULT_THEME_MODE` (`system`, `light` or `dark`).

An unknown value in these variables falls back to the built-in one and is logged at startup; every theme stays available whatever the default is. All the variables are listed in the [environment reference](/docs/reference/environment/).

## Fonts

Fonts are bundled with Looty, nothing is fetched from a font service.
