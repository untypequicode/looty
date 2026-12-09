// Polices des zones de texte des diapositives (ADR 0023, issue #528). Liste courte et choisie, polices libres (SIL OFL 1.1)
// livrées avec Looty par @fontsource (aucun CDN) ; le chargement est dans fontLoader.ts. La même liste d'identifiants est
// validée côté serveur dans collaboration/slides.js (SLIDE_FONTS).

export type FontCategory = 'sans' | 'serif' | 'display' | 'mono'

export interface SlideFont {
  id: string
  /** Nom affiché (nom propre de la police, identique en français et en anglais). */
  name: string
  category: FontCategory
  /** Famille CSS déclarée par @fontsource. */
  family: string
  /** Pile complète : la famille, puis une police du système de la même catégorie. */
  stack: string
}

const SANS = "system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
const SERIF = "Georgia, 'Times New Roman', serif"
const MONO = "ui-monospace, 'SF Mono', Menlo, Consolas, monospace"
const font = (id: string, name: string, category: FontCategory, family: string, fallback: string): SlideFont => ({
  id, name, category, family, stack: `'${family}', ${fallback}`,
})

/**
 * Sans : Inter (neutre, lisible de loin), Figtree (rond, accueillant), IBM Plex Sans (technique, posé).
 * Serif : Newsreader (éditorial, pour les citations et les longs textes).
 * Display : Bricolage Grotesque (titres à caractère), Big Shoulders Display (étroite, affiches et chiffres).
 * Mono : JetBrains Mono et IBM Plex Mono (code, données).
 */
export const FONTS: readonly SlideFont[] = [
  font('inter', 'Inter', 'sans', 'Inter Variable', SANS),
  font('figtree', 'Figtree', 'sans', 'Figtree Variable', SANS),
  font('plex-sans', 'IBM Plex Sans', 'sans', 'IBM Plex Sans Variable', SANS),
  font('newsreader', 'Newsreader', 'serif', 'Newsreader Variable', SERIF),
  font('bricolage', 'Bricolage Grotesque', 'display', 'Bricolage Grotesque Variable', SANS),
  font('big-shoulders', 'Big Shoulders Display', 'display', 'Big Shoulders Display Variable', `Impact, 'Arial Narrow', ${SANS}`),
  font('jetbrains-mono', 'JetBrains Mono', 'mono', 'JetBrains Mono Variable', MONO),
  font('plex-mono', 'IBM Plex Mono', 'mono', 'IBM Plex Mono', MONO),
]

export const FONT_CATEGORIES: readonly FontCategory[] = ['sans', 'serif', 'display', 'mono']

const BY_ID = new Map(FONTS.map((f) => [f.id, f]))

/** Police d'un identifiant ; `undefined` (police du thème) pour une valeur absente, inconnue ou d'un autre type. */
export function slideFont(value: unknown): SlideFont | undefined {
  return typeof value === 'string' ? BY_ID.get(value) : undefined
}

/** Valeur de `font-family` d'une zone de texte : la pile de la police choisie, sinon `undefined` (police du thème). */
export function fontFamilyOf(value: unknown): string | undefined {
  return slideFont(value)?.stack
}

/** Identifiants de polices utilisés par ces éléments (sans doublon, valeurs inconnues ignorées). */
export function fontsUsed(elements: readonly { props: Record<string, unknown> }[]): string[] {
  const out = new Set<string>()
  for (const e of elements) { const f = slideFont(e.props.font); if (f) out.add(f.id) }
  return [...out]
}
