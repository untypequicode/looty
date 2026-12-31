/**
 * Apparence : identifiants des thèmes et des couleurs d'accent, et résolution du choix affiché.
 * Les listes reprennent celles du serveur (backend/src/theme.rs).
 */

export const THEMES = ['nocturne', 'sumi', 'grille', 'metro', 'cocon', 'riso', 'surligneur', 'departs', 'tampon', 'graphite'] as const
export type ThemeId = (typeof THEMES)[number]

export const ACCENTS = ['theme', 'indigo', 'orange', 'bleu', 'vert', 'jaune', 'noir'] as const
export type AccentId = (typeof ACCENTS)[number]

/** Thèmes livrés (tous) ; un identifiant inconnu revient à Nocturne. */
export const AVAILABLE_THEMES: readonly ThemeId[] = THEMES

/** Pastille de chaque couleur d'accent (sur fond clair), pour les sélecteurs. */
export const ACCENT_SWATCH: Record<Exclude<AccentId, 'theme'>, string> = {
  indigo: '#4b4fe3', orange: '#ff5a1f', bleu: '#1f5bff', vert: '#12a36a', jaune: '#ffd60a', noir: '#111111',
}

export const BUILT_IN = { theme: 'nocturne' as ThemeId, accent: 'indigo' as AccentId }

export function isTheme(v: unknown): v is ThemeId {
  return typeof v === 'string' && (AVAILABLE_THEMES as readonly string[]).includes(v)
}
export function isAccent(v: unknown): v is AccentId {
  return typeof v === 'string' && (ACCENTS as readonly string[]).includes(v)
}

interface Level { theme?: unknown; accent?: unknown }

/**
 * Le niveau le plus proche gagne : la personne dans l'espace, la personne partout, l'espace, l'instance,
 * puis le thème intégré (même ordre que backend/src/theme.rs). Une valeur inconnue (ou un thème pas encore livré) est ignorée.
 */
export function resolveAppearance(member?: Level | null, account?: Level | null, workspace?: Level | null, instance?: Level | null): { theme: ThemeId; accent: AccentId } {
  const levels = [member, account, workspace, instance]
  const theme = levels.map((l) => l?.theme).find(isTheme) ?? BUILT_IN.theme
  const accent = levels.map((l) => l?.accent).find(isAccent) ?? BUILT_IN.accent
  return { theme, accent }
}
