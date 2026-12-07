import type { ThemeId } from './appearance.ts'

/**
 * Colours of each theme for the appearance picker preview, copied from the theme files
 * (`tokens.css`, `themes.css`, `themes/<id>.css`): [--bg, --bg-sidebar, --bg-card, --text, --accent] per mode.
 * `tests/themePreview.test.ts` fails when a theme file changes and this map does not follow.
 */
export type PreviewColours = [bg: string, sidebar: string, card: string, text: string, accent: string]

export const THEME_PREVIEW: Record<ThemeId, { dark: PreviewColours; light: PreviewColours }> = {
  nocturne: { dark: ['#0c0d10', '#0f1014', '#14151a', '#edeef2', '#4b4fe3'], light: ['#fbfbfc', '#f4f5f7', '#ffffff', '#16171c', '#4b4fe3'] },
  sumi: { dark: ['#161614', '#1c1b19', '#1d1c1a', '#ece9e4', '#f06a4f'], light: ['#f8f8f5', '#efeee9', '#ffffff', '#23221f', '#c0391f'] },
  grille: { dark: ['#0c0c0c', '#111111', '#141414', '#ededed', '#ff5a1f'], light: ['#ffffff', '#fafafa', '#ffffff', '#111111', '#ff5a1f'] },
  metro: { dark: ['#0e1729', '#0a1222', '#15213a', '#eef1f5', '#f5a524'], light: ['#f3f5f8', '#0e1729', '#ffffff', '#0e1729', '#0e1729'] },
  cocon: { dark: ['#191817', '#191817', '#232220', '#eeece8', '#3dd47a'], light: ['#eeedea', '#eeedea', '#ffffff', '#1f1e1c', '#0f7f45'] },
  riso: { dark: ['#10131b', '#1e3577', '#171b26', '#eef0ea', '#ff4fa3'], light: ['#f4f5f0', '#2b4c9b', '#ffffff', '#18213e', '#ff3f98'] },
  surligneur: { dark: ['#151618', '#1a1b1e', '#1c1d20', '#e8e8e4', '#f1e35c'], light: ['#fbfbfd', '#f1f2f5', '#ffffff', '#1b1d21', '#1b1d21'] },
  departs: { dark: ['#0e0f11', '#08090a', '#16171a', '#edede8', '#ffb21e'], light: ['#ecece8', '#141518', '#ffffff', '#141518', '#141518'] },
  tampon: { dark: ['#0a1020', '#0f1b36', '#141d33', '#e6eaf4', '#ff5c63'], light: ['#f5f6fa', '#13244a', '#ffffff', '#0f1a33', '#d2252c'] },
  graphite: { dark: ['#0e0e10', '#131316', '#16161a', '#ededef', '#2563eb'], light: ['#ffffff', '#f7f7f8', '#ffffff', '#18181b', '#2563eb'] },
}
