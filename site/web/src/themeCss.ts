// Jetons de thème du site : lus (à la construction) dans les feuilles de l'application, qui restent l'unique source.
// frontend/app/assets/css/{tokens.css, themes.css, themes/<id>.css, overrides.css} : on n'en garde que les blocs de jetons
// (couleurs, polices, rayons, mouvement), pas les règles propres aux écrans de l'application (.card, .btn, .sidebar…)
// qui entreraient en collision avec les classes du site.
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

export const THEME_IDS = ['nocturne', 'sumi', 'grille', 'metro', 'cocon', 'riso', 'surligneur', 'departs', 'tampon', 'graphite'] as const
export type ThemeId = (typeof THEME_IDS)[number]
export const ACCENT_IDS = ['theme', 'indigo', 'orange', 'bleu', 'vert', 'jaune', 'noir'] as const

// Le site se construit depuis site/web (npm run build ; dans Docker : /w/site/web, avec /w/frontend copié).
const CSS_DIR = resolve(process.cwd(), '../../frontend/app/assets/css')
const read = (file: string) => readFileSync(resolve(CSS_DIR, file), 'utf8')

interface Rule { sel: string; body: string }

/** Règles de premier niveau (les @media, @keyframes… sont sautés avec leur contenu). */
function topRules(css: string): Rule[] {
  const src = css.replace(/\/\*[\s\S]*?\*\//g, '')
  const out: Rule[] = []
  let depth = 0, start = 0, sel = '', bodyStart = 0
  for (let i = 0; i < src.length; i++) {
    const c = src[i]
    if (c === '{') {
      if (depth === 0) { sel = src.slice(start, i).trim(); bodyStart = i + 1 }
      depth++
    } else if (c === '}') {
      depth--
      if (depth === 0) {
        if (!sel.startsWith('@')) out.push({ sel, body: src.slice(bodyStart, i).trim() })
        start = i + 1
      }
    }
  }
  return out
}

const dark = (id: string) => `:root:not(.light)[data-look='${id}']`
const light = (id: string) => `:root.light[data-look='${id}']`
const shared = (id: string) => `:root[data-look='${id}']`

interface Parsed { base: { dark: string; light: string }; themes: Record<string, { dark: string[]; light: string[]; shared: string[]; side: { light: boolean; body: string }[] }>; accents: Rule[] }
let cache: Parsed | undefined

function parse(): Parsed {
  if (cache) return cache
  const tokens = topRules(read('tokens.css'))
  const base = { dark: tokens.find((r) => r.sel === ':root')?.body ?? '', light: tokens.find((r) => r.sel === 'html.light')?.body ?? '' }
  if (!base.dark || !base.light) throw new Error('tokens.css : blocs « :root » et « html.light » introuvables')
  const themes: Parsed['themes'] = {}
  const files: [string, string][] = [['graphite', 'themes.css'], ...THEME_IDS.filter((i) => i !== 'nocturne' && i !== 'graphite').map((i) => [i, `themes/${i}.css`] as [string, string])]
  for (const [id, file] of files) {
    const rules = topRules(read(file))
    const pick = (sel: string) => rules.filter((r) => r.sel === sel).map((r) => r.body)
    // Barre latérale : certains thèmes la gardent foncée en clair et y refont les jetons de texte (règles « .sidebar »).
    const side: { light: boolean; body: string }[] = []
    for (const r of rules) {
      const part = r.sel.split(',').map((x) => x.trim()).find((x) => x === `:root[data-look='${id}'] .sidebar` || x === `:root.light[data-look='${id}'] .sidebar`)
      if (part) side.push({ light: part.startsWith(':root.light'), body: r.body })
    }
    themes[id] = { dark: pick(dark(id)), light: pick(light(id)), shared: pick(shared(id)), side }
    if (!themes[id].dark.length || !themes[id].light.length) throw new Error(`${file} : jetons sombres ou clairs introuvables pour « ${id} »`)

  }
  themes.nocturne = { dark: [], light: [], shared: [], side: [] }
  // Couleurs d'accent : overrides.css, chargé après tous les thèmes dans l'application (même ordre ici, voir rootThemeCss).
  const accents = topRules(read('overrides.css')).filter((r) => r.sel.includes('[data-accent='))
  if (!accents.length) throw new Error('overrides.css : couleurs d\'accent introuvables')
  return (cache = { base, themes, accents })
}

/** Feuille de la page : jetons du thème d'après `data-look` / `data-accent` de <html> (mêmes sélecteurs que l'application). */
export function rootThemeCss(): string {
  const p = parse()
  const out = [`:root { ${p.base.dark} }`, `:root.light { ${p.base.light} }`]
  for (const id of THEME_IDS) {
    const t = p.themes[id]
    for (const b of t.dark) out.push(`${dark(id)} { ${b} }`)
    for (const b of t.light) out.push(`${light(id)} { ${b} }`)
    for (const b of t.shared) out.push(`${shared(id)} { ${b} }`)
  }
  for (const r of p.accents) out.push(`${r.sel} { ${r.body} }`)
  return out.join('\n')
}

/**
 * Aperçus : les sélecteurs de l'application ne visent que <html>, on reprend donc les mêmes jetons sur un conteneur
 * `.pv[data-pv="<id>"]`, qui suit le mode clair/sombre de la page. Chaque thème part de la base Nocturne puis la remplace
 * (spécificité plus forte), si bien que l'aperçu ne dépend pas du thème choisi pour la page. Les accents de la page ne le touchent pas.
 */
export function previewThemeCss(): string {
  const p = parse()
  const out = [`:root:not(.light) .pv { ${p.base.dark} }`, `:root.light .pv { ${p.base.light} }`]
  for (const id of THEME_IDS) {
    const t = p.themes[id]
    const d = `:root:not(.light) .pv[data-pv='${id}']`, l = `:root.light .pv[data-pv='${id}']`
    for (const b of [...t.shared, ...t.dark]) out.push(`${d} { ${b} }`)
    for (const b of [...t.shared, ...t.light]) out.push(`${l} { ${b} }`)
    for (const sd of t.side) out.push(`${sd.light ? ':root.light ' : ''}.pv[data-pv='${id}'] .pv-side { ${sd.body} }`)
  }
  return out.join('\n')
}

/** Valeur d'un jeton (premier bloc qui le définit, mode sombre ou clair) : pastilles de palette des thèmes. */
export function tokenOf(id: ThemeId, name: string, mode: 'dark' | 'light' = 'dark'): string {
  const p = parse()
  const bodies = id === 'nocturne' ? [mode === 'dark' ? p.base.dark : p.base.light] : [...p.themes[id][mode], ...p.themes[id].shared]
  for (const body of bodies) {
    const m = body.match(new RegExp(`(?:^|[;\\s])${name}\\s*:\\s*([^;]+);`))
    if (m) return m[1].trim()
  }
  return ''
}

/** Trois pastilles par thème : fond, texte, accent (sombre), lues dans les jetons. */
export function palette(id: ThemeId): [string, string, string] {
  return [tokenOf(id, '--bg'), tokenOf(id, '--text'), tokenOf(id, '--accent')]
}
