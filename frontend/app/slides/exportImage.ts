import { createVNode, render, type AppContext } from 'vue'
import type * as Y from 'yjs'
import SlideView from '~/components/slides/SlideView.vue'
import { PREVIEW_MAX, fitPreview } from '~/slides/preview'
import { readSlide, readSource, slideIds, slideSize, type Slide } from '~/slides/model'
import { fontsUsed } from '~/slides/fonts'
import { loadSlideFonts } from '~/slides/fontLoader'

/**
 * Export des diapositives en PNG, SVG et HTML autonome (issue #497, ADR 0023), entièrement dans le
 * navigateur (ADR 0003 et 0008 : le travail lourd reste côté client). Le rendu est celui de l'éditeur
 * (SlideView, DOM + SVG, 1920 x 1080) monté hors écran, puis recopié avec ses styles calculés : les
 * jetons du thème (`var(--text)`, `var(--bg-elevated)`, ...) sont ainsi remplacés par les couleurs
 * concrètes du thème choisi au moment de l'export. Les polices utilisées (texte, KaTeX) sont incorporées
 * en data URL, les images (`/uploads/...`) aussi : le fichier est autonome et ressemble à l'application.
 *
 * Retouche d'image (#502) : le recadrage (image agrandie et décalée dans une boîte `overflow: hidden`), le
 * masque (`clip-path`) et les filtres (`filter`) sont des styles calculés de SlideView ; ils passent donc
 * tels quels dans les PNG, SVG et HTML (voir FORCED : ces propriétés ne sont jamais écartées).
 *
 * Le « SVG » est un SVG dont le contenu est un `foreignObject` XHTML (le texte reste du texte, les
 * formes restent des formes) ; il s'ouvre dans les navigateurs, pas dans les éditeurs de dessin.
 */

const XHTML = 'http://www.w3.org/1999/xhtml'
const SVGNS = 'http://www.w3.org/2000/svg'

export interface ExportResult { blob: Blob; filename: string; warnings: string[] }
export type FontNeeds = Map<string, { family: string; weight: number; style: string; chars: Set<string> }>
interface Rendered { markup: string; needs: FontNeeds; warnings: string[]; w: number; h: number }

// --- Styles par défaut des balises (pour ne recopier que ce qui diffère) ---

let frame: HTMLIFrameElement | null = null
const defaults = new Map<string, Map<string, string>>()

function frameDoc(): Document {
  if (!frame || !frame.isConnected) {
    frame = document.createElement('iframe')
    frame.setAttribute('aria-hidden', 'true')
    frame.style.cssText = 'position:fixed;left:-10000px;top:0;width:0;height:0;border:0;visibility:hidden'
    document.body.appendChild(frame)
    defaults.clear()
    const d = frame.contentDocument!
    d.open()
    d.write('<!doctype html><html><body></body></html>')
    d.close()
  }
  return frame.contentDocument!
}
function defaultsOf(el: Element): Map<string, string> {
  const key = `${el.namespaceURI}|${el.localName}`
  let m = defaults.get(key)
  if (m) return m
  const d = frameDoc()
  const probe = d.createElementNS(el.namespaceURI, el.localName)
  d.body.appendChild(probe)
  const cs = d.defaultView!.getComputedStyle(probe)
  m = new Map()
  for (let i = 0; i < cs.length; i++) m.set(cs[i]!, cs.getPropertyValue(cs[i]!))
  probe.remove()
  defaults.set(key, m)
  return m
}

/** Propriétés qui comptent pour une forme SVG (les autres viennent de ses attributs). */
const SVG_PROPS = ['fill', 'fill-opacity', 'fill-rule', 'stroke', 'stroke-width', 'stroke-opacity', 'stroke-linecap', 'stroke-linejoin', 'stroke-dasharray', 'opacity', 'color', 'visibility', 'display']

/** Propriétés de la retouche d'image : recopiées dès qu'elles ont une valeur, quoi qu'en disent les valeurs par défaut. */
const FORCED = new Set(['filter', 'clip-path'])

function styleOf(el: Element, parentCs: CSSStyleDeclaration | null): string {
  const cs = getComputedStyle(el)
  const out: string[] = []
  if (el.namespaceURI === SVGNS && el.localName !== 'svg') {
    for (const p of SVG_PROPS) out.push(`${p}:${cs.getPropertyValue(p)}`)
    return out.join(';')
  }
  const def = defaultsOf(el)
  for (let i = 0; i < cs.length; i++) {
    const p = cs[i]!
    const v = cs.getPropertyValue(p)
    if (v === def.get(p) && (!parentCs || v === parentCs.getPropertyValue(p)) && !(FORCED.has(p) && v !== 'none')) continue
    out.push(`${p}:${v}`)
  }
  return out.join(';')
}

// --- Images et polices ---

const dataCache = new Map<string, Promise<string>>()
function toDataUrl(url: string): Promise<string> {
  let p = dataCache.get(url)
  if (!p) {
    p = fetch(url, { credentials: 'same-origin' }).then(async (r) => {
      if (!r.ok) throw new Error(String(r.status))
      const blob = await r.blob()
      return await new Promise<string>((res, rej) => { const fr = new FileReader(); fr.onload = () => res(String(fr.result)); fr.onerror = () => rej(fr.error); fr.readAsDataURL(blob) })
    })
    p.catch(() => dataCache.delete(url))
    dataCache.set(url, p)
  }
  return p
}

const SKIP = new Set(['script', 'style', 'noscript', 'template', 'iframe', 'link'])

async function cloneTree(src: Element, parentCs: CSSStyleDeclaration | null, needs: FontNeeds, warnings: string[], isRoot = false): Promise<Element | null> {
  if (SKIP.has(src.localName)) return null
  const dst = src.cloneNode(false) as Element
  for (const a of [...dst.attributes]) if (a.name === 'class' || a.name === 'style' || a.name.startsWith('data-')) dst.removeAttribute(a.name)
  const cs = getComputedStyle(src)
  let css = styleOf(src, isRoot ? null : parentCs)
  if (isRoot) css = css.replace(/(^|;)transform:[^;]*/g, '$1transform:none')
  if (css) dst.setAttribute('style', css)
  if (src.localName === 'img') {
    const url = (src as HTMLImageElement).currentSrc || (src as HTMLImageElement).src
    try { dst.setAttribute('src', await toDataUrl(url)) } catch { dst.removeAttribute('src'); warnings.push(url) }
    dst.removeAttribute('srcset')
  }
  for (const c of src.childNodes) {
    if (c.nodeType === 3) {
      const text = c.textContent ?? ''
      dst.appendChild(document.createTextNode(text))
      if (text.trim()) {
        const key = `${cs.fontFamily}|${cs.fontWeight}|${cs.fontStyle}`
        let n = needs.get(key)
        if (!n) needs.set(key, (n = { family: cs.fontFamily, weight: Number(cs.fontWeight) || 400, style: cs.fontStyle, chars: new Set() }))
        for (const ch of text) n.chars.add(ch)
      }
    } else if (c.nodeType === 1) {
      const k = await cloneTree(c as Element, cs, needs, warnings)
      if (k) dst.appendChild(k)
    }
  }
  return dst
}

const names = (family: string) => family.split(',').map((f) => f.trim().replace(/^["']|["']$/g, '').toLowerCase()).filter(Boolean)
const inRange = (cp: number, range: string) => range.split(',').some((r) => {
  const m = /^U\+([0-9A-F?]+)(?:-([0-9A-F]+))?$/i.exec(r.trim())
  if (!m) return false
  if (m[1]!.includes('?')) return cp >= parseInt(m[1]!.replace(/\?/g, '0'), 16) && cp <= parseInt(m[1]!.replace(/\?/g, 'F'), 16)
  const lo = parseInt(m[1]!, 16)
  return cp >= lo && cp <= (m[2] ? parseInt(m[2], 16) : lo)
})
const weightRange = (w: string): [number, number] => {
  const n = w.match(/\d+/g)?.map(Number) ?? []
  if (w === 'bold') return [700, 700]
  return n.length ? [n[0]!, n[n.length - 1]!] : [400, 400]
}

function* fontRules(rules: CSSRuleList): Generator<CSSFontFaceRule> {
  for (const r of rules) {
    if (r instanceof CSSFontFaceRule) yield r
    else if ('cssRules' in r) yield* fontRules((r as CSSGroupingRule).cssRules)
  }
}

/** CSS `@font-face` des polices réellement utilisées par ces textes, avec leurs fichiers en data URL. */
export async function fontFaceCss(needs: FontNeeds): Promise<string> {
  const rules: CSSFontFaceRule[] = []
  for (const sheet of document.styleSheets) {
    try { rules.push(...fontRules(sheet.cssRules)) } catch { /* feuille d'un autre domaine : illisible */ }
  }
  const byFamily = new Map<string, CSSFontFaceRule[]>()
  for (const r of rules) {
    const f = names(r.style.getPropertyValue('font-family'))[0]
    if (f) byFamily.set(f, [...(byFamily.get(f) ?? []), r])
  }
  const picked = new Set<CSSFontFaceRule>()
  for (const need of needs.values()) {
    for (const fam of names(need.family)) {
      const list = byFamily.get(fam)
      if (!list) continue
      const italic = need.style !== 'normal'
      const sameStyle = list.filter((r) => ((r.style.getPropertyValue('font-style') || 'normal') !== 'normal') === italic)
      const pool = sameStyle.length ? sameStyle : list
      const exact = pool.filter((r) => { const [lo, hi] = weightRange(r.style.getPropertyValue('font-weight') || '400'); return need.weight >= lo && need.weight <= hi })
      for (const r of exact.length ? exact : pool) {
        const range = r.style.getPropertyValue('unicode-range')
        if (range && ![...need.chars].some((c) => inRange(c.codePointAt(0)!, range))) continue
        picked.add(r)
      }
    }
  }
  const out: string[] = []
  for (const r of picked) {
    const src = r.style.getPropertyValue('src')
    const urls = [...src.matchAll(/url\(\s*["']?([^"')]+)["']?\s*\)\s*(?:format\(\s*["']?([\w-]+)["']?\s*\))?/g)]
    const best = urls.find((u) => u[2] === 'woff2') ?? urls[0]
    if (!best) continue
    try {
      const abs = new URL(best[1]!, r.parentStyleSheet?.href ?? document.baseURI).href
      const data = abs.startsWith('data:') ? abs : await toDataUrl(abs)
      const get = (p: string) => r.style.getPropertyValue(p)
      out.push(`@font-face{font-family:${get('font-family')};font-style:${get('font-style') || 'normal'};font-weight:${get('font-weight') || '400'};${get('unicode-range') ? `unicode-range:${get('unicode-range')};` : ''}src:url(${data})${best[2] ? ` format("${best[2]}")` : ''}}`)
    } catch { /* police introuvable : le texte garde la police de repli */ }
  }
  return out.join('\n')
}

// --- Rendu hors écran ---

async function settle(host: HTMLElement, mathIds: string[]): Promise<void> {
  const ready = () => {
    for (const id of mathIds) if (!host.querySelector(`[data-el="${id}"] .katex, [data-el="${id}"] .sm-src`)) return false
    // Formules du texte (#554) : KaTeX se charge à la demande, la source LaTeX s'affiche d'ici là.
    if (host.querySelector('.sm-pending')) return false
    for (const c of host.querySelectorAll<HTMLElement>('[data-type="code"] code')) {
      const lang = /language-([\w+#.-]+)/.exec(c.className)?.[1]
      if (lang && lang !== 'plaintext' && (c.textContent ?? '').trim() && !c.classList.contains('hljs')) return false
    }
    for (const i of host.querySelectorAll('img')) if (!i.complete) return false
    return true
  }
  const start = performance.now()
  await new Promise((r) => requestAnimationFrame(() => r(null)))
  while (!ready() && performance.now() - start < 2500) await new Promise((r) => setTimeout(r, 50))
  await Promise.race([document.fonts?.ready, new Promise((r) => setTimeout(r, 1500))])
  await new Promise((r) => requestAnimationFrame(() => r(null)))
}

/** Rend une diapositive hors écran (taille logique, échelle 1) et la recopie en XHTML autonome (sans polices). */
async function renderSlide(ctx: AppContext, doc: Y.Doc, slide: Slide): Promise<Rendered> {
  const { w, h } = slideSize(doc)
  await loadSlideFonts(fontsUsed(slide.elements))
  const host = document.createElement('div')
  host.setAttribute('aria-hidden', 'true')
  host.style.cssText = `position:fixed;left:-100000px;top:0;width:${w}px;height:${h}px;pointer-events:none`
  document.body.appendChild(host)
  try {
    const vnode = createVNode(SlideView, { doc, slide, size: { w, h }, tick: 0 })
    vnode.appContext = ctx
    render(vnode, host)
    await settle(host, slide.elements.filter((e) => e.type === 'math' && readSource(doc, slide.id, e.id).trim()).map((e) => e.id))
    const stage = host.querySelector<HTMLElement>('.sv-stage')!
    const needs: FontNeeds = new Map()
    const warnings: string[] = []
    const clone = (await cloneTree(stage, null, needs, warnings, true))!
    clone.setAttribute('xmlns', XHTML)
    return { markup: new XMLSerializer().serializeToString(clone), needs, warnings, w, h }
  } finally {
    render(null, host)
    host.remove()
  }
}

function svgDocument(r: Rendered, fonts: string): string {
  const style = fonts ? `<style>${fonts.replace(/</g, '\\3c ')}</style>` : ''
  return `<svg xmlns="${SVGNS}" width="${r.w}" height="${r.h}" viewBox="0 0 ${r.w} ${r.h}"><foreignObject x="0" y="0" width="${r.w}" height="${r.h}"><div xmlns="${XHTML}" style="width:${r.w}px;height:${r.h}px;overflow:hidden">${style}${r.markup}</div></foreignObject></svg>`
}

async function toPng(svg: string, w: number, h: number): Promise<Blob> {
  // data: et non blob: (Chrome teinterait le canevas à cause du foreignObject).
  const img = new Image()
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
  await img.decode()
  // Les polices en data URL d'une image SVG se chargent juste après le décodage.
  await new Promise((r) => setTimeout(r, 80))
  const canvas = document.createElement('canvas')
  canvas.width = w
  canvas.height = h
  canvas.getContext('2d')!.drawImage(img, 0, 0, w, h)
  return await new Promise<Blob>((res, rej) => canvas.toBlob((b) => (b ? res(b) : rej(new Error('png'))), 'image/png'))
}

/** SVG autonome de la première diapositive pour les listes (vide : rien à montrer ou trop lourd), voir preview.ts. */
export async function firstSlidePreview(ctx: AppContext, doc: Y.Doc): Promise<string> {
  const id = slideIds(doc)[0]
  const slide = id ? readSlide(doc, id) : null
  if (!slide?.elements.length) return ''
  const r = await renderSlide(ctx, doc, slide)
  const withFonts = svgDocument(r, await fontFaceCss(r.needs))
  return fitPreview([withFonts, ...(withFonts.length > PREVIEW_MAX ? [svgDocument(r, '')] : [])])
}

export const fileSlug = (title: string) => (title.normalize('NFKD').replace(/[̀-ͯ]/g, '').replace(/[^\w.-]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 60) || 'presentation')

export interface ExportOptions { format: 'png' | 'svg'; ids: string[]; title: string; onProgress?: (done: number, total: number) => void }

/** Une diapositive : un fichier ; plusieurs : une archive zip (`<titre>-01.png`, ...). */
export async function exportSlideImages(ctx: AppContext, doc: Y.Doc, o: ExportOptions): Promise<ExportResult> {
  const warnings = new Set<string>()
  const slug = fileSlug(o.title)
  const files: { name: string; blob: Blob }[] = []
  for (const [i, id] of o.ids.entries()) {
    const slide = readSlide(doc, id)
    if (!slide) continue
    const r = await renderSlide(ctx, doc, slide)
    r.warnings.forEach((w) => warnings.add(w))
    const svg = svgDocument(r, await fontFaceCss(r.needs))
    const name = `${slug}-${String(slideIds(doc).indexOf(id) + 1).padStart(2, '0')}.${o.format}`
    files.push({ name, blob: o.format === 'svg' ? new Blob([svg], { type: 'image/svg+xml' }) : await toPng(svg, r.w, r.h) })
    o.onProgress?.(i + 1, o.ids.length)
  }
  if (files.length === 1) return { blob: files[0]!.blob, filename: files[0]!.name, warnings: [...warnings] }
  const { default: JSZip } = await import('jszip')
  const zip = new JSZip()
  for (const f of files) zip.file(f.name, f.blob)
  return { blob: await zip.generateAsync({ type: 'blob' }), filename: `${slug}-${o.format}.zip`, warnings: [...warnings] }
}

const escHtml = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

/**
 * Fichier HTML autonome : toutes les diapositives, une à la fois, mises à l'échelle de la fenêtre,
 * flèches, Page précédente/suivante, espace, Début et Fin pour naviguer. Les notes du présentateur n'y sont pas.
 */
export async function exportHtml(ctx: AppContext, doc: Y.Doc, title: string, onProgress?: (done: number, total: number) => void): Promise<ExportResult> {
  const ids = slideIds(doc)
  const needs: FontNeeds = new Map()
  const warnings = new Set<string>()
  const sections: string[] = []
  let size = { w: 1920, h: 1080 }
  for (const [i, id] of ids.entries()) {
    const r = await renderSlide(ctx, doc, readSlide(doc, id)!)
    size = { w: r.w, h: r.h }
    r.needs.forEach((v, k) => { const n = needs.get(k); if (n) v.chars.forEach((c) => n.chars.add(c)); else needs.set(k, v) })
    r.warnings.forEach((w) => warnings.add(w))
    sections.push(`<section class="slide" aria-label="${i + 1} / ${ids.length}"${i ? ' hidden' : ''}><div class="stage" style="width:${r.w}px;height:${r.h}px">${r.markup}</div></section>`)
    onProgress?.(i + 1, ids.length)
  }
  const fonts = await fontFaceCss(needs)
  const body = getComputedStyle(document.body)
  const page = `<!doctype html>
<html lang="${escHtml(document.documentElement.lang || 'en')}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escHtml(title)}</title>
<style>
${fonts}
html,body{margin:0;height:100%;overflow:hidden;background:${body.backgroundColor};color:${body.color};font-family:sans-serif}
.slide{position:fixed;inset:0;display:flex;align-items:center;justify-content:center}
.slide[hidden]{display:none}
.stage{position:absolute;left:50%;top:50%;transform-origin:0 0;overflow:hidden}
#n{position:fixed;right:12px;bottom:8px;font-size:13px;opacity:.7;pointer-events:none}
</style>
</head>
<body>
${sections.join('\n')}
<div id="n" aria-live="polite"></div>
<script>
(function(){
var s=[].slice.call(document.querySelectorAll('.slide')),i=0,W=${size.w},H=${size.h},n=document.getElementById('n');
function fit(){var k=Math.min(innerWidth/W,innerHeight/H);s.forEach(function(e){var t=e.firstChild;t.style.transform='scale('+k+') translate(-50%,-50%)';t.style.transformOrigin='0 0';t.style.left=(innerWidth/2)+'px';t.style.top=(innerHeight/2)+'px';t.style.marginLeft='0';});}
function go(k){k=Math.max(0,Math.min(s.length-1,k));s[i].hidden=true;i=k;s[i].hidden=false;n.textContent=(i+1)+' / '+s.length;location.hash=String(i+1);}
addEventListener('keydown',function(e){var k=e.key;if(k==='ArrowRight'||k==='ArrowDown'||k==='PageDown'||k===' '||k==='Enter')go(i+1);else if(k==='ArrowLeft'||k==='ArrowUp'||k==='PageUp'||k==='Backspace')go(i-1);else if(k==='Home')go(0);else if(k==='End')go(s.length-1);else return;e.preventDefault();});
addEventListener('click',function(e){go(e.clientX>innerWidth/2?i+1:i-1);});
addEventListener('resize',fit);
fit();go((parseInt(location.hash.slice(1),10)||1)-1);
})();
</script>
</body>
</html>
`
  return { blob: new Blob([page], { type: 'text/html' }), filename: `${fileSlug(title)}.html`, warnings: [...warnings] }
}

export function downloadBlob(blob: Blob, filename: string): void {
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = filename
  document.body.appendChild(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(a.href), 10000)
}
