// Présentations (ADR 0023) : document Yjs « slides:<page> » (meta, slides). Ce module garde la
// version du format (SLIDES_SCHEMA, avec frontend/app/slides/model.ts) et calcule le résumé
// enregistré avec l'état : nombre de diapositives et plan textuel (recherche, graphe, export).
const Y = require('yjs')

/** Version du format des présentations : les interfaces plus anciennes sont refusées. */
const SLIDES_SCHEMA = 2
const SLIDES_PREFIX = 'slides:'
const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
const slidesId = (name) => (name.startsWith(SLIDES_PREFIX) && UUID_RE.test(name.slice(SLIDES_PREFIX.length)) ? name.slice(SLIDES_PREFIX.length) : null)

/**
 * Thème de présentation (#526) : `meta.theme` (identifiant) et `meta.themeMode` (light | dark), champs additifs.
 * Mêmes identifiants que THEMES de frontend/app/slides/theme.ts (un test de l'interface le vérifie).
 * Une valeur inconnue (écrite par une version plus récente ou par un client mal élevé) retombe sur le défaut.
 */
const THEME_IDS = ['looty', 'edition', 'riso', 'departs', 'sumi', 'grille']
const DEFAULT_THEME = 'looty'
const DEFAULT_THEME_MODE = 'light'
const normalizeThemeId = (v) => (typeof v === 'string' && THEME_IDS.includes(v) ? v : DEFAULT_THEME)
const normalizeThemeMode = (v) => (v === 'dark' || v === 'light' ? v : DEFAULT_THEME_MODE)

/** Thème validé d'un état enregistré : { theme, mode }. */
function slidesTheme(state) {
  const doc = new Y.Doc()
  try {
    Y.applyUpdate(doc, state)
    const meta = doc.getMap('meta')
    return { theme: normalizeThemeId(meta.get('theme')), mode: normalizeThemeMode(meta.get('themeMode')) }
  } finally {
    doc.destroy()
  }
}

 * Polices proposées aux zones de texte (issue #528) : la propriété `props.font` d'un élément ne porte que
 * l'un de ces identifiants (liste identique à FONTS de frontend/app/slides/fonts.ts). Toute autre valeur
 * (identifiant inconnu, type inattendu) est ignorée : l'élément garde la police du thème.
 */
const SLIDE_FONTS = ['inter', 'figtree', 'plex-sans', 'newsreader', 'bricolage', 'big-shoulders', 'jetbrains-mono', 'plex-mono']
const cleanSlideFont = (v) => (typeof v === 'string' && SLIDE_FONTS.includes(v) ? v : null)

/** Texte d'un nœud XML (paragraphes séparés par des retours à la ligne). */
function nodeText(node) {
  if (node instanceof Y.XmlText) return node.toDelta().map((d) => (typeof d.insert === 'string' ? d.insert : '')).join('')
  if (node instanceof Y.XmlElement && (node.nodeName === 'mathInline' || node.nodeName === 'mathBlock')) {
    // Formule : la source LaTeX reste dans le texte (recherche, plan), entre $ ou $$.
    const src = node.toArray().map((c) => (c instanceof Y.XmlText ? c.toString() : '')).join('')
    if (!src) return ''
    return node.nodeName === 'mathBlock' ? `\n$$${src}$$\n` : `$${src}$`
  }
  if (node instanceof Y.XmlFragment) {
    const inner = node.toArray().map(nodeText).join('')
    return node instanceof Y.XmlElement ? `${inner}\n` : inner
  }
  return ''
}

/** Lignes de données d'un graphique (propriété `data`, JSON) : « catégorie : série valeur, … », bornées comme le format (12 × 6). */
function chartRows(raw) {
  if (typeof raw !== 'string' || !raw || raw.length > 6000) return []
  try {
    const d = JSON.parse(raw)
    const cats = (Array.isArray(d.categories) ? d.categories : []).slice(0, 12)
    const series = (Array.isArray(d.series) ? d.series : []).slice(0, 6)
    const clean = (v) => (typeof v === 'string' ? v.replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, 40) : '')
    // Même lecture que le client (chart.ts) : nombres et chaînes numériques (virgule décimale admise), bornés à ±1e9.
    const num = (x) => {
      const n = typeof x === 'number' ? x : typeof x === 'string' ? Number(x.replace(',', '.').trim()) : NaN
      return Number.isFinite(n) ? Math.max(-1e9, Math.min(1e9, n)) : 0
    }
    return cats.map((c, i) => `${clean(c) || i + 1} : ${series.map((s) => { const v = Array.isArray(s && s.values) ? num(s.values[i]) : 0; return `${clean(s && s.name) ? clean(s.name) + ' ' : ''}${v}` }).join(', ')}`)
  } catch { return [] }
}

/** Nombre de diapositives et plan textuel (une rubrique par diapositive), borné pour la base. */
function slidesSummary(state) {
  const doc = new Y.Doc()
  try {
    Y.applyUpdate(doc, state)
    const rows = []
    doc.getMap('slides').forEach((s, id) => {
      if (s instanceof Y.Map) rows.push({ id, pos: Number(s.get('pos')) || 0, s })
    })
    rows.sort((a, b) => a.pos - b.pos || (a.id < b.id ? -1 : 1))
    const out = rows.map(({ s }, i) => {
      const parts = []
      const els = []
      const m = s.get('elements')
      if (m instanceof Y.Map) m.forEach((e, id) => { if (e instanceof Y.Map) els.push({ id, z: Number(e.get('z')) || 0, e }) })
      els.sort((a, b) => a.z - b.z || (a.id < b.id ? -1 : 1))
      for (const { e } of els) {
        const t = e.get('text')
        if (t instanceof Y.XmlFragment) {
          const text = nodeText(t).replace(/\n{2,}/g, '\n').trim()
          if (text) parts.push(text)
        }
        const source = e.get('source')
        if (source instanceof Y.Text && source.length) parts.push(source.toString())
        const table = e.get('table')
        if (table instanceof Y.Map) {
          const rowIds = table.get('rows')
          const colIds = table.get('cols')
          const cells = table.get('cells')
          if (rowIds instanceof Y.Array && colIds instanceof Y.Array && cells instanceof Y.Map) {
            const lines = rowIds.toArray().map((r) => colIds.toArray().map((c) => { const t = cells.get(`${r}:${c}`); return t instanceof Y.Text ? t.toString() : '' }).join(' | '))
            const text = lines.join('\n').trim()
            if (text.replace(/[\s|]/g, '')) parts.push(text)
          }
        }
        const alt = e.get('alt')
        if (e.get('type') === 'embed') {
          // Intégration (#496) : titre mémorisé et adresse extérieure d'une vidéo ; ni l'identifiant d'une page ni un fichier envoyé.
          const p = e.get('props')
          const title = p instanceof Y.Map && typeof p.get('title') === 'string' ? p.get('title').trim() : ''
          if (title && title !== alt) parts.push(title)
          const src = p instanceof Y.Map ? p.get('src') : ''
          if (p instanceof Y.Map && p.get('kind') === 'video' && typeof src === 'string' && /^https?:\/\//i.test(src)) parts.push(src)
        }
        if (e.get('type') === 'chart') {
          // Graphique (#501) : titre mémorisé puis une ligne par catégorie (valeurs de chaque série).
          const p = e.get('props')
          const title = p instanceof Y.Map && typeof p.get('title') === 'string' ? p.get('title').trim() : ''
          if (title && title !== alt) parts.push(title)
          const rows = p instanceof Y.Map ? chartRows(p.get('data')) : []
          if (rows.length) parts.push(rows.join('\n'))
        }
        if (typeof alt === 'string' && alt) parts.push(alt)
      }
      const notes = s.get('notes')
      const n = notes instanceof Y.Text ? notes.toString() : ''
      if (n) parts.push(n)
      return `## ${i + 1}\n${parts.join('\n')}`
    })
    return { count: rows.length, text: out.join('\n\n').slice(0, 200000) }
  } finally {
    doc.destroy()
  }
}

/**
 * Identifiant de la première diapositive d'une présentation neuve : le même que INITIAL_SLIDE_ID de
 * frontend/app/slides/model.ts. Deux personnes qui ouvrent un document neuf en même temps écrivent
 * alors la même clé, et une seule diapositive subsiste.
 */
const INITIAL_SLIDE_ID = '00000000-0000-4000-8000-000000000001'

/**
 * État d'une présentation neuve (méta et une diapositive vide), fabriqué par le serveur : tout le monde
 * reçoit le même document de départ au lieu de l'initialiser chacun de son côté (même contenu que
 * initDoc de frontend/app/slides/model.ts).
 */
function initialSlidesState() {
  const doc = new Y.Doc()
  try {
    doc.transact(() => {
      const meta = doc.getMap('meta')
      meta.set('schema', SLIDES_SCHEMA)
      meta.set('width', 1920)
      meta.set('height', 1080)
      meta.set('theme', DEFAULT_THEME)
      meta.set('themeMode', DEFAULT_THEME_MODE)
      const s = new Y.Map()
      doc.getMap('slides').set(INITIAL_SLIDE_ID, s)
      s.set('id', INITIAL_SLIDE_ID)
      s.set('pos', 1)
      s.set('layout', 'blank')
      s.set('background', 'default')
      s.set('notes', new Y.Text())
      s.set('elements', new Y.Map())
    })
    return Buffer.from(Y.encodeStateAsUpdate(doc))
  } finally {
    doc.destroy()
  }
}

module.exports = { SLIDE_FONTS, cleanSlideFont, SLIDES_SCHEMA, INITIAL_SLIDE_ID, THEME_IDS, slidesId, slidesSummary, initialSlidesState, normalizeThemeId, normalizeThemeMode, slidesTheme }
