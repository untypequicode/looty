import type * as Y from 'yjs'
import { LOCAL, metaOf } from './model.ts'
import { PALETTE_KEYS } from './render.ts'

/**
 * Thème de présentation (issue #526, ADR 0023) : une propriété du document (`meta.theme` et
 * `meta.themeMode`, champs additifs, pas de hausse de SLIDES_SCHEMA) qui règle la palette, les polices
 * et le style des formes de toutes les diapositives. Il est identique pour toutes les personnes qui
 * regardent, et il a ses propres variantes claire et sombre choisies par l'auteur : il ne suit ni le
 * thème de l'application ni son mode, ce qui rend les exports et l'impression déterministes.
 *
 * Les couleurs des éléments restent des clés de palette (`blue`, `red`...) ou des « défauts » : le
 * thème n'est appliqué qu'en redéfinissant, sur la diapositive, les jetons que le rendu lit déjà
 * (`--text`, `--bg-elevated`, `--pal-*`, `--font`...). Rien ne change dans les éléments eux-mêmes.
 * Les polices sont celles que l'application livre déjà (`fonts` nomme le thème d'application qui les charge).
 */

export type ThemeMode = 'light' | 'dark'

/** Une variante : fond, surface (code, en-têtes de tableau), textes, trait, accent et la palette de 11 couleurs. */
export interface ThemeVariant {
  bg: string
  surface: string
  text: string
  text2: string
  line: string
  accent: string
  accentText: string
  onAccent: string
  /** Dans l'ordre de PALETTE_KEYS : gray brown red orange yellow green teal blue indigo purple pink. */
  pal: readonly string[]
}

export interface PresentationTheme {
  id: string
  /** Thème d'application dont les polices sont chargées (voir utils/themeFonts.ts). */
  fonts: string
  font: string
  fontDisplay: string
  fontMono: string
  /** Rayon par défaut des rectangles (unités de diapositive) et des cartes. */
  radius: number
  headingWeight: number
  /** Espacement des lettres des titres, en em. */
  headingTracking: number
  headingCase: 'none' | 'uppercase'
  light: ThemeVariant
  dark: ThemeVariant
}

const INTER = "'Inter Variable', 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
const JB = "'JetBrains Mono Variable', 'JetBrains Mono', 'SF Mono', ui-monospace, Menlo, monospace"

export const THEMES: readonly PresentationTheme[] = [
  {
    // Le décor de Looty : Nocturne, indigo, Inter.
    id: 'looty', fonts: 'nocturne', font: INTER, fontDisplay: INTER, fontMono: JB, radius: 8, headingWeight: 600, headingTracking: -0.02, headingCase: 'none',
    light: {
      bg: '#fbfbfc', surface: '#f0f1f5', text: '#16171c', text2: '#555865', line: '#d3d5de', accent: '#4b4fe3', accentText: '#3d41d0', onAccent: '#ffffff',
      pal: ['#6b6b76', '#8a5a3c', '#c93636', '#a64f0d', '#80600a', '#1a7648', '#0c7377', '#1c64bd', '#4f4fd1', '#7a45d6', '#c2307f'],
    },
    dark: {
      bg: '#15161b', surface: '#1f2027', text: '#edeef2', text2: '#a3a6b3', line: '#383a45', accent: '#4b4fe3', accentText: '#a3a7ff', onAccent: '#ffffff',
      pal: ['#9a9aa6', '#c49a7a', '#f27a7a', '#f2994a', '#f2c94c', '#4cb782', '#3fc1c4', '#4ea7fc', '#8c8cff', '#b18cff', '#f27ab5'],
    },
  },
  {
    // Édition : papier chaud, encre, un seul rouge de sang de boeuf ; titres en serif.
    id: 'edition', fonts: 'surligneur',
    font: "'IBM Plex Sans Variable', 'IBM Plex Sans', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
    fontDisplay: "'Newsreader Variable', 'Newsreader', Georgia, 'Times New Roman', serif",
    fontMono: "'IBM Plex Mono', 'JetBrains Mono', 'SF Mono', ui-monospace, Menlo, monospace",
    radius: 2, headingWeight: 500, headingTracking: -0.01, headingCase: 'none',
    light: {
      bg: '#f7f2e8', surface: '#ebe3d1', text: '#1f1b16', text2: '#554c40', line: '#c6b9a0', accent: '#8c2a1c', accentText: '#8c2a1c', onAccent: '#fbf6ea',
      pal: ['#6a6358', '#7d4a26', '#b0281a', '#a44d0a', '#7a5c00', '#2f6b34', '#17676a', '#24558f', '#3f3f9c', '#6c3a8f', '#a32a64'],
    },
    dark: {
      bg: '#1b1814', surface: '#27231d', text: '#f0e8d8', text2: '#b5aa96', line: '#4a4236', accent: '#e08a6e', accentText: '#eb9d83', onAccent: '#1b1814',
      pal: ['#a39b8c', '#c79a70', '#ee8070', '#e69a5a', '#e4c25a', '#8fc27e', '#6fc2bd', '#82b0e6', '#a5a6ee', '#c49ae6', '#e888b0'],
    },
  },
  {
    // Riso : encres vives sur papier crème, formes très arrondies, titres lourds.
    id: 'riso', fonts: 'riso',
    font: "'Schibsted Grotesk Variable', 'Schibsted Grotesk', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
    fontDisplay: "'Bricolage Grotesque Variable', 'Bricolage Grotesque', 'Schibsted Grotesk Variable', -apple-system, sans-serif",
    fontMono: JB, radius: 28, headingWeight: 800, headingTracking: -0.025, headingCase: 'none',
    light: {
      bg: '#fff6e5', surface: '#fde7bd', text: '#1b1a3a', text2: '#4a4768', line: '#d9c08a', accent: '#d62839', accentText: '#b8101f', onAccent: '#ffffff',
      pal: ['#5f5b73', '#7a4a2a', '#c1121f', '#a84400', '#7a5c00', '#176f36', '#00707a', '#1d4fd0', '#4338ca', '#7b2cbf', '#be1558'],
    },
    dark: {
      bg: '#1a1830', surface: '#26234a', text: '#fff0d6', text2: '#c3bce0', line: '#4a4580', accent: '#ff6b6b', accentText: '#ff8f8f', onAccent: '#1a1830',
      pal: ['#b4afcf', '#d29a6e', '#ff7b7b', '#ffa24d', '#ffd23f', '#6fdc8c', '#4fd8d8', '#7aa8ff', '#a29bff', '#c792ff', '#ff85c0'],
    },
  },
  {
    // Départs : tableau d'affichage de gare, ambre sur noir ; angles vifs, titres en capitales condensées.
    id: 'departs', fonts: 'departs',
    font: "'Archivo Variable', 'Archivo', system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif",
    fontDisplay: "'Big Shoulders Display Variable', 'Big Shoulders Display', 'Archivo Narrow', 'Arial Narrow', sans-serif",
    fontMono: JB, radius: 0, headingWeight: 800, headingTracking: 0.01, headingCase: 'uppercase',
    light: {
      bg: '#f4f1ea', surface: '#e6e1d4', text: '#101010', text2: '#46433b', line: '#b5af9d', accent: '#f5a300', accentText: '#7d5100', onAccent: '#101010',
      pal: ['#5c5a52', '#7a4b22', '#b3200f', '#984800', '#74550a', '#1c6f33', '#0d6b6b', '#1b509a', '#3b3f9e', '#6a3a96', '#a8245f'],
    },
    dark: {
      bg: '#0d0d0d', surface: '#1b1b1b', text: '#f5f1e6', text2: '#b8b3a3', line: '#3e3e3e', accent: '#ffb21e', accentText: '#ffb21e', onAccent: '#0d0d0d',
      pal: ['#aaa699', '#c99a64', '#ff6b57', '#ffa033', '#ffd23a', '#5fd17a', '#4fd1c5', '#6ab0ff', '#9aa0ff', '#c39bff', '#ff7fb5'],
    },
  },
  {
    // Sumi : papier washi, encre de Chine, un vermillon ; titres en mincho.
    id: 'sumi', fonts: 'sumi',
    font: "'Zen Kaku Gothic New', 'Hiragino Kaku Gothic ProN', 'Yu Gothic', system-ui, -apple-system, 'Segoe UI', sans-serif",
    fontDisplay: "'Zen Old Mincho', 'Hiragino Mincho ProN', 'Yu Mincho', Georgia, serif",
    fontMono: "'DM Mono', ui-monospace, 'SF Mono', Menlo, monospace",
    radius: 2, headingWeight: 600, headingTracking: 0, headingCase: 'none',
    light: {
      bg: '#f5f2ea', surface: '#e8e3d5', text: '#1c1c1c', text2: '#514d45', line: '#c3bba7', accent: '#b3261e', accentText: '#a3201a', onAccent: '#ffffff',
      pal: ['#605d55', '#6e4a30', '#a82a22', '#964b0e', '#6f5508', '#3d6b3a', '#25666a', '#2c5a85', '#3d4a86', '#6b4580', '#96385e'],
    },
    dark: {
      bg: '#14130f', surface: '#211f19', text: '#ece7da', text2: '#aaa496', line: '#403c33', accent: '#e0584c', accentText: '#ee7b70', onAccent: '#14130f',
      pal: ['#a9a497', '#c19a74', '#e5766b', '#e09a58', '#dcc065', '#96c48b', '#79bdb9', '#86aed6', '#a1aae0', '#bf9fd6', '#dc8aa9'],
    },
  },
  {
    // Grille : feuille blanche et noir pur, un orange de sécurité ; chasse fixe et angles à peine adoucis.
    id: 'grille', fonts: 'grille',
    font: "'Geist Variable', 'Geist', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
    fontDisplay: "'Geist Variable', 'Geist', -apple-system, sans-serif",
    fontMono: "'Geist Mono Variable', 'Geist Mono', ui-monospace, 'SF Mono', Menlo, monospace",
    radius: 4, headingWeight: 600, headingTracking: -0.03, headingCase: 'none',
    light: {
      bg: '#ffffff', surface: '#efefef', text: '#0a0a0a', text2: '#525252', line: '#cfcfcf', accent: '#c2410c', accentText: '#b23a0a', onAccent: '#ffffff',
      pal: ['#666666', '#855028', '#c41e1e', '#a64a00', '#7a5a00', '#18763f', '#0b7479', '#1860c4', '#4343c4', '#7338c8', '#bd2a76'],
    },
    dark: {
      bg: '#0b0b0c', surface: '#19191b', text: '#fafafa', text2: '#a1a1a1', line: '#38383b', accent: '#ff7a3d', accentText: '#ff9a68', onAccent: '#0b0b0c',
      pal: ['#a1a1a1', '#c9966a', '#ff7878', '#ff9d4d', '#f5cf4a', '#52c78a', '#3fc8cc', '#5aaeff', '#9a9aff', '#b794ff', '#ff82bd'],
    },
  },
]

export const DEFAULT_THEME = 'looty'
export const DEFAULT_MODE: ThemeMode = 'light'
export const THEME_IDS: readonly string[] = THEMES.map((t) => t.id)

/** Identifiant connu, sinon le thème par défaut (un document écrit par une version plus récente reste lisible). */
export const normalizeThemeId = (v: unknown): string => (typeof v === 'string' && THEME_IDS.includes(v) ? v : DEFAULT_THEME)
export const normalizeThemeMode = (v: unknown): ThemeMode => (v === 'dark' || v === 'light' ? v : DEFAULT_MODE)
export const themeOf = (id: unknown): PresentationTheme => THEMES.find((t) => t.id === id) ?? THEMES[0]!

/** `id` null : aucun thème enregistré (présentation d'avant les thèmes), elle suit les jetons de l'application. */
export interface ThemeChoice { id: string | null; mode: ThemeMode }

export function readTheme(doc: Y.Doc): ThemeChoice {
  const m = metaOf(doc)
  return { id: m.has('theme') ? normalizeThemeId(m.get('theme')) : null, mode: normalizeThemeMode(m.get('themeMode')) }
}

/** Change le thème et/ou la variante (une transaction annulable) ; une valeur inconnue est refusée. */
export function setTheme(doc: Y.Doc, patch: Partial<ThemeChoice>): void {
  const m = metaOf(doc)
  doc.transact(() => {
    if (patch.id === null) { if (m.has('theme')) m.delete('theme') }
    else if (patch.id !== undefined && THEME_IDS.includes(patch.id) && m.get('theme') !== patch.id) m.set('theme', patch.id)
    if (patch.mode !== undefined && (patch.mode === 'light' || patch.mode === 'dark') && m.get('themeMode') !== patch.mode) m.set('themeMode', patch.mode)
  }, LOCAL)
}

/** Jetons CSS qui habillent une diapositive : ils remplacent ceux de l'application à l'intérieur de la scène. */
export function themeVars(id: unknown, mode: unknown): Record<string, string> {
  if (id === null) return {} // aucun thème : les jetons de l'application s'appliquent
  const t = themeOf(id)
  const m = normalizeThemeMode(mode)
  const v = t[m]
  const out: Record<string, string> = {
    '--text': v.text, '--text-2': v.text2, '--text-3': v.text2,
    '--bg': v.bg, '--bg-elevated': v.bg, '--bg-panel': v.bg, '--bg-code': v.surface, '--bg-column': v.surface, '--bg-card': v.surface,
    '--border': v.line, '--border-strong': v.line, '--border-focus': v.accent,
    '--accent': v.accent, '--accent-text': v.accentText, '--text-on-accent': v.onAccent,
    '--accent-soft': `color-mix(in srgb, ${v.accent} 16%, ${v.bg})`,
    '--font': t.font, '--font-display': t.fontDisplay, '--font-mono': t.fontMono,
    '--r-sm': `${Math.min(t.radius, 6)}px`, '--r-md': `${t.radius}px`,
    '--slide-radius': String(t.radius),
    '--slide-heading-weight': String(t.headingWeight),
    '--slide-heading-tracking': `${t.headingTracking}em`,
    '--slide-heading-case': t.headingCase,
    colorScheme: m,
  }
  PALETTE_KEYS.forEach((k, i) => {
    out[`--pal-${k}`] = v.pal[i]!
    out[`--pal-${k}-bg`] = `color-mix(in srgb, ${v.pal[i]} 30%, transparent)`
  })
  return out
}

/** Rayon par défaut des rectangles pour ce thème. */
export const themeRadius = (id: unknown): number => (id === null ? 0 : themeOf(id).radius)
