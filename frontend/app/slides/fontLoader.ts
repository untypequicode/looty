// Chargement des polices des diapositives (issue #528) : comme utils/themeFonts.ts, des imports dynamiques de
// feuilles @fontsource (fichiers woff2 servis par Looty, font-display: swap), faits une seule fois et seulement pour
// les polices réellement utilisées. Une erreur réseau laisse la police de repli de la pile.
import type * as Y from 'yjs'
import { fontsUsed, slideFont } from './fonts'
import { readSlide, slideIds } from './model'

const SOURCES: Record<string, () => Promise<unknown>[]> = {
  inter: () => [import('@fontsource-variable/inter/wght.css'), import('@fontsource-variable/inter/wght-italic.css')],
  figtree: () => [import('@fontsource-variable/figtree/wght.css'), import('@fontsource-variable/figtree/wght-italic.css')],
  'plex-sans': () => [import('@fontsource-variable/ibm-plex-sans/wght.css'), import('@fontsource-variable/ibm-plex-sans/wght-italic.css')],
  newsreader: () => [import('@fontsource-variable/newsreader/wght.css'), import('@fontsource-variable/newsreader/wght-italic.css')],
  bricolage: () => [import('@fontsource-variable/bricolage-grotesque/wght.css')],
  'big-shoulders': () => [import('@fontsource-variable/big-shoulders-display/wght.css')],
  'jetbrains-mono': () => [import('@fontsource-variable/jetbrains-mono/wght.css'), import('@fontsource-variable/jetbrains-mono/wght-italic.css')],
  'plex-mono': () => [import('@fontsource/ibm-plex-mono/400.css'), import('@fontsource/ibm-plex-mono/700.css'), import('@fontsource/ibm-plex-mono/400-italic.css'), import('@fontsource/ibm-plex-mono/700-italic.css')],
}

const loading = new Map<string, Promise<void>>()

/** Charge (une fois) une police ; un identifiant inconnu ne fait rien. */
export function loadSlideFont(id: unknown): Promise<void> {
  const f = slideFont(id)
  if (!f || typeof window === 'undefined') return Promise.resolve()
  let p = loading.get(f.id)
  if (!p) {
    p = Promise.all(SOURCES[f.id]!()).then(() => undefined, () => { loading.delete(f.id) })
    loading.set(f.id, p)
  }
  return p
}

/** Télécharge les fichiers de police (normal, gras, italique) : une feuille importée ne les demande qu'à l'usage. */
async function loadFaces(families: readonly string[], timeoutMs = 3000): Promise<void> {
  if (!families.length || typeof document === 'undefined' || !document.fonts?.load) return
  const jobs = families.flatMap((fam) => [`1em "${fam}"`, `700 1em "${fam}"`, `italic 1em "${fam}"`].map((d) => document.fonts.load(d).catch(() => [])))
  await Promise.race([Promise.all(jobs), new Promise((r) => setTimeout(r, timeoutMs))])
}

/** Charge plusieurs polices (exports, impression) : feuilles, puis fichiers de police (borné dans le temps). */
export async function loadSlideFonts(ids: readonly unknown[]): Promise<void> {
  await Promise.all(ids.map(loadSlideFont))
  await loadFaces([...new Set(ids.map((i) => slideFont(i)?.family).filter((f): f is string => !!f))])
}

/** Charge les polices de tout le document et attend qu'elles soient prêtes (impression, exports). */
export async function loadDeckFonts(doc: Y.Doc): Promise<void> {
  await loadSlideFonts(slideIds(doc).flatMap((id) => fontsUsed(readSlide(doc, id)?.elements ?? [])))
}
