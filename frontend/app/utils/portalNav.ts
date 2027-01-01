/**
 * Menu d'un portail vu par le visiteur (GLOSSARY : *Portail*) : calculs purs sur l'arbre renvoyé par le serveur.
 */
export type PortalType = 'section' | 'page' | 'slides' | 'latex' | 'typst' | 'notebook' | 'site' | 'study' | 'file'

export interface PortalEntry {
  key: string
  type: PortalType
  title: string
  icon: string | null
  /** Adresse dans le portail ; absente pour une section. */
  path: string | null
  children: PortalEntry[]
  /** Section : adresse de sa page d'index. */
  index?: string
  /** Faux : laissé hors de l'accueil en tuiles, avec ce qu'il porte (absent : il y va). */
  home?: false
}

/** Dernier morceau d'une adresse (`l2-info-x7Kd9…` → le code, `analyse-ab3d` → la clé) : lui seul compte. */
export const codeOf = (segment: string): string => segment.slice(segment.lastIndexOf('-') + 1)

/** Adresse d'un document du portail dont l'accueil est `root` (`/p/<nom>-<code>`, ou `/` sur son domaine). */
export function isPortalDoc(root: string, pathname: string): boolean {
  const start = root.endsWith('/') ? root : `${root}/`
  return pathname.startsWith(start) && /^[^/]+$/.test(pathname.slice(start.length))
}

/** Documents dans l'ordre de lecture (les sections n'en sont pas). */
export function readingOrder(nav: readonly PortalEntry[]): PortalEntry[] {
  return nav.flatMap((e) => [...(e.path ? [e] : []), ...readingOrder(e.children)])
}

/** De la racine à l'élément (lui compris) ; vide s'il n'est pas dans le menu. */
export function trail(nav: readonly PortalEntry[], key: string): PortalEntry[] {
  for (const e of nav) {
    if (e.key === key) return [e]
    const below = trail(e.children, key)
    if (below.length) return [e, ...below]
  }
  return []
}

export function neighbours(nav: readonly PortalEntry[], key: string): { prev: PortalEntry | null; next: PortalEntry | null } {
  const list = readingOrder(nav)
  const i = list.findIndex((e) => e.key === key)
  return { prev: i > 0 ? list[i - 1]! : null, next: i >= 0 && i < list.length - 1 ? list[i + 1]! : null }
}

export interface PortalHome { type: 'first' | 'page' | 'tiles'; key: string | null }

/** Document ouvert à l'adresse du portail : la page d'accueil choisie si elle est en ligne, sinon le premier. */
export function homeEntry(nav: readonly PortalEntry[], home: PortalHome): PortalEntry | null {
  // Tuiles : l'accueil n'est pas un document.
  if (home.type === 'tiles') return null
  const list = readingOrder(nav)
  return (home.type === 'page' && list.find((e) => e.key === home.key)) || list[0] || null
}

/** Ce que montre l'accueil en tuiles : sans les éléments laissés hors de l'accueil ni les sections qui n'y gardent rien. */
export function homeTree(nav: readonly PortalEntry[]): PortalEntry[] {
  return nav.flatMap((e) => {
    if (e.home === false) return []
    const children = homeTree(e.children)
    return e.path || children.length ? [{ ...e, children }] : []
  })
}

/** Groupe d'une tuile d'accueil : les documents d'une sous-section (titre) ou de la section elle-même (titre nul). */
export interface TileGroup { key: string; title: string | null; docs: PortalEntry[] }

/**
 * Contenu d'une tuile à plat : les documents les moins profonds de la section (passée par `homeTree`), sans leurs
 * sous-documents. Les sous-sections sont traversées et deviennent des intertitres ; les documents de la section d'abord.
 */
export function tileGroups(section: PortalEntry): TileGroup[] {
  const groups: TileGroup[] = []
  const walk = (s: PortalEntry, title: string | null) => {
    const docs = s.children.filter((c) => c.path)
    if (docs.length) groups.push({ key: s.key, title, docs })
    for (const c of s.children) if (!c.path) walk(c, c.title)
  }
  walk(section, null)
  return groups
}
