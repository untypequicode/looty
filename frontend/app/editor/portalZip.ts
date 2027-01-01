/**
 * Portail entier dans une archive lisible sans Looty ni connexion (ADR 0028) : une page HTML par document, un sommaire,
 * et les fichiers d'origine (PDF, notebooks, images…). Fabriquée dans le navigateur du visiteur, à partir de ce qu'il lit déjà.
 */
import type { AppContext } from 'vue'
import katexCss from 'katex/dist/katex.min.css?inline'
import { useRendering, type PortalItem, type PortalSite } from '~/composables/usePortalSite'
import type { StudyCorrection } from '~/composables/useStudy'
import { translate as t } from '~/composables/useI18n'
import { codeOf, isPortalDoc, readingOrder, type PortalEntry } from '~/utils/portalNav'
import { encodePath, type CopyFiles } from '~/utils/portalOffline'
import { EXPORT_CSS, renderForExport } from './exportDoc'
import { holdImages } from './visitorMode'
import { renderChatMarkdown } from './chatMarkdown'

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!)
/** Nom de fichier accepté partout (Windows compris). */
export const safeName = (s: string) => s.replace(/[\\/:*?"<>|\u0000-\u001f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/\.+$/, '').slice(0, 80).trim() || 'document'
/** Le même, extension gardée. */
const fileName = (s: string) => { const ext = /\.[A-Za-z0-9]{1,8}$/.exec(s)?.[0] ?? ''; return safeName(s.slice(0, s.length - ext.length)) + ext }

const CSS = `${EXPORT_CSS}
.top, .steps { display: flex; justify-content: space-between; gap: 16px; font-size: .9em; }
.steps { margin-top: 3em; padding-top: 1em; border-top: 1px solid color-mix(in srgb, currentColor 14%, transparent); }
.files { padding: 0; list-style: none; } .files li { margin: .4em 0; }
.toc ul { list-style: none; padding-left: 1.2em; } .toc > ul { padding: 0; } .toc li { margin: .35em 0; }
.q { margin: 1.6em 0; padding-top: 1em; border-top: 1px solid color-mix(in srgb, currentColor 14%, transparent); }
svg { max-width: 100%; height: auto; }
`

/** Un document HTML ; `up` : chemin vers la racine de l'archive. */
const page = (title: string, body: string, up = '') => `<!doctype html>
<html lang="${esc(document.documentElement.lang || 'fr')}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(title)}</title>
<link rel="stylesheet" href="${up}style/katex.css">
<link rel="stylesheet" href="${up}style/style.css">
</head>
<body>
${body}
</body>
</html>
`

/** Diagrammes, graphes et dessins : leur image, car leur source n'est lisible que dans Looty. */
async function drawBlocks(html: string): Promise<string> {
  const doc = new DOMParser().parseFromString(html, 'text/html')
  const { resolveStyle } = await import('./diagramStyles')
  let n = 0
  for (const el of Array.from(doc.querySelectorAll<HTMLElement>('[data-type="mermaid"], [data-type="graph"], [data-type="excalidraw"]'))) {
    const style = resolveStyle(el.dataset.style)
    try {
      if (el.dataset.type === 'mermaid') {
        const { diagramEngine, renderDiagram } = await import('./diagrams')
        el.innerHTML = (await renderDiagram(diagramEngine(el.dataset.engine), `zip-mermaid-${++n}`, el.textContent ?? '', false, style)).svg
      } else if (el.dataset.type === 'graph') {
        const { renderGraphImage } = await import('./graphCore')
        const img = doc.createElement('img')
        img.src = await renderGraphImage(el.textContent ?? '', false, style)
        el.replaceChildren(img)
      } else {
        const scene = JSON.parse(el.dataset.scene || '{}')
        const { exportToSvg } = await import('@excalidraw/excalidraw')
        el.innerHTML = scene.elements?.length ? (await exportToSvg({ elements: scene.elements, appState: { ...(scene.appState ?? {}), exportBackground: false }, files: scene.files ?? {} })).outerHTML : ''
        delete el.dataset.scene
      }
    } catch { /* bloc vide ou en erreur : sa source reste */ }
  }
  // Contenus d'autres sites : un lien, rien ne se charge à l'ouverture du fichier.
  for (const el of Array.from(doc.querySelectorAll<HTMLElement>('iframe[src]'))) {
    const a = doc.createElement('a')
    a.href = a.textContent = el.getAttribute('src')!
    el.replaceWith(a)
  }
  return doc.body.innerHTML
}

export async function portalZip(o: {
  site: PortalSite
  base: string
  item: (key: string) => Promise<PortalItem>
  answers: (key: string) => Promise<StudyCorrection[]>
  ctx: AppContext
  onProgress?: (part: number) => void
}): Promise<{ blob: Blob; name: string }> {
  const { default: JSZip } = await import('jszip')
  const zip = new JSZip()
  const get = async (url: string) => {
    const r = await fetch(url, { credentials: 'same-origin' })
    if (!r.ok) throw new Error(`${r.status} ${url}`)
    return r
  }
  zip.file('style/style.css', CSS)
  // Polices des formules, en woff2 seulement : lisible par tous les navigateurs actuels.
  const css = katexCss.replace(/,url\([^)]*\)\s*format\("(woff|truetype)"\)/g, '')
  const fonts = [...new Set([...css.matchAll(/url\(([^)]+)\)/g)].map((m) => m[1]!.replace(/["']/g, '')).filter((u) => !u.startsWith('data:')))]
  let katex = css
  for (const f of fonts) {
    const name = f.split('/').pop()!.split('?')[0]!
    zip.file(`style/fonts/${name}`, await (await get(new URL(f, `${location.origin}/_nuxt/`).href)).blob())
    katex = katex.split(f).join(`fonts/${name}`)
  }
  zip.file('style/katex.css', katex)

  const list = readingOrder(o.site.nav)
  const num = (i: number) => String(i + 1).padStart(String(list.length).length, '0')
  const files = new Map(list.map((e, i) => [e.key, { html: `documents/${num(i)} ${safeName(e.title)}.html`, dir: `files/${num(i)} ${safeName(e.title)}` }]))
  const { files: assets } = (await (await get(`${o.base}/copy`)).json()) as CopyFiles
  const url = (path: string) => encodePath(path)
  let done = 0
  for (const [i, e] of list.entries()) {
    const it = await o.item(e.key)
    useRendering(o.site, it)
    const at = files.get(e.key)!
    const here = (name: string) => `../${url(`${at.dir}/${name}`)}`
    /** Nom d'un fichier du portail dans l'archive : lisible pour les fichiers principaux. */
    const named = (name: string) => (name === 'file' ? fileName(it.name ?? e.title) : name === 'output.pdf' ? `${safeName(e.title)}.pdf` : name === 'sources.zip' ? `${safeName(e.title)}.zip` : name)
    const mine = assets.filter((a) => a.key === e.key)
    for (const a of mine) zip.file(`${at.dir}/${named(a.name)}`, await (await get(`${it.files}${encodePath(a.name)}`)).blob())
    /** Adresse d'un fichier de l'élément, ou d'un autre document du portail, vers l'archive. */
    const link = (href: string): string => {
      if (href.startsWith('#') || href.startsWith('data:')) return href
      const u = new URL(href, location.origin)
      const [path, hash] = [u.pathname, u.hash]
      if (path.startsWith(it.files)) return here(named(decodeURIComponent(path.slice(it.files.length))))
      const to = u.origin === location.origin && isPortalDoc(o.site.path, path) ? files.get(codeOf(path)) : null
      return to ? url(to.html.slice('documents/'.length)) + hash : u.href
    }
    const text = async (html: string) => {
      const d = new DOMParser().parseFromString(await renderForExport(await drawBlocks(holdImages(html)), { link }), 'text/html')
      for (const img of Array.from(d.querySelectorAll('img[src]'))) img.setAttribute('src', link(img.getAttribute('src')!))
      return d.body.innerHTML
    }
    /** Texte d'un entraînement : du Markdown, comme à l'écran. */
    const md = (src: string) => text(renderChatMarkdown(src))
    const parts: string[] = []
    const linked: { href: string; label: string }[] = []
    if (it.canvas) parts.push(`<p><img src="${here('canvas.svg')}" alt=""></p>`)
    if (it.html) parts.push(await text(it.html))
    if (it.project) {
      if (it.project.has_pdf) linked.push({ href: here(named('output.pdf')), label: `${e.title}.pdf` })
      if (it.project.notebooks.length) {
        const [{ notebookToHtml }, { renderMarkdown, sanitizeOutputHtml, projectResolver }] = await Promise.all([import('./notebookExport'), import('./notebookMarkdown')])
        for (const nb of it.project.notebooks) {
          const raw = JSON.parse(await (await get(`${it.files}nb/${encodePath(nb)}`)).text()) as { cells?: { cell_type: string; source: string | string[]; outputs?: unknown[]; execution_count?: number | null; attachments?: never; metadata?: Record<string, unknown> }[] }
          const resolve = projectResolver(nb, it.project.images ?? [], ([p]) => (p ? here(`img/${p}`) : null))
          const html = notebookToHtml((raw.cells ?? []).map((c) => ({ type: c.cell_type === 'markdown' || c.cell_type === 'raw' ? c.cell_type : 'code', source: Array.isArray(c.source) ? c.source.join('') : c.source ?? '', outputs: c.outputs as never, count: c.execution_count, attachments: c.attachments, metadata: c.metadata })), {
            title: nb, lang: document.documentElement.lang, sanitize: sanitizeOutputHtml, renderMarkdown: (src, attachments) => holdImages(renderMarkdown(src, { attachments, resolve })),
          }).replace(/<link rel="stylesheet" href="https:[^"]*katex[^"]*">/, '<link rel="stylesheet" href="../style/katex.css">')
          const name = `documents/${num(i)} ${safeName(e.title)} - ${safeName(nb.replace(/\.ipynb$/i, ''))}.html`
          zip.file(name, html)
          linked.push({ href: url(name.slice('documents/'.length)), label: nb })
        }
      }
      if (it.project.sources) linked.push({ href: here(named('sources.zip')), label: t('portal.site.sources') })
    }
    if (it.type === 'site' && it.project?.main) linked.push({ href: here(`site/${it.project.main}`), label: t('portal.site.fullPage') })
    if (it.type === 'slides' && it.state) {
      const [Y, { exportHtml }] = await Promise.all([import('yjs'), import('~/slides/exportImage')])
      const doc = new Y.Doc()
      Y.applyUpdate(doc, Uint8Array.from(atob(it.state), (c) => c.charCodeAt(0)))
      const ctx = { ...o.ctx, provides: Object.assign(Object.create(o.ctx.provides), { uploadShare: `portal:${it.files}` }) } as AppContext
      const name = `documents/${num(i)} ${safeName(e.title)} - ${safeName(t('portal.keep.slides'))}.html`
      zip.file(name, (await exportHtml(ctx, doc, e.title)).blob)
      doc.destroy()
      linked.push({ href: url(name.slice('documents/'.length)), label: t('portal.keep.slidesOpen') })
    }
    if (it.type === 'file') linked.push({ href: here(named('file')), label: it.name ?? e.title })
    if (it.type === 'study') {
      const known = new Map((await o.answers(e.key).catch(() => [])).map((a) => [a.item_id, a]))
      for (const q of it.items ?? []) {
        const a = known.get(q.id ?? '')
        const choices = q.choices ?? []
        const right = new Set<string>([a?.answer?.choice, ...(a?.answer?.choices ?? [])].filter(Boolean))
        const good = q.type === 'flashcard' ? String(q.answer?.back ?? '') : choices.filter((c) => right.has(c.id)).map((c) => `- ${c.text}`).join('\n') || ((a?.answer?.accepted ?? []) as string[]).join(', ')
        const options = await Promise.all(choices.map(async (c) => `<li>${await md(c.text)}</li>`))
        const answer = good || a?.explanation ? `<details><summary>${esc(t('portal.keep.answer'))}</summary>${await md(good)}${a?.explanation ? await md(a.explanation) : ''}</details>` : ''
        parts.push(`<div class="q">${await md(q.prompt)}${options.length ? `<ul>${options.join('')}</ul>` : ''}${answer}</div>`)
      }
    }
    if (linked.length) parts.push(`<ul class="files">${linked.map((l) => `<li><a href="${esc(l.href)}">${esc(l.label)}</a></li>`).join('')}</ul>`)
    const [prev, next] = [list[i - 1], list[i + 1]]
    const step = (x: PortalEntry | undefined, arrow: [string, string]) => (x ? `<a href="${esc(url(files.get(x.key)!.html.slice('documents/'.length)))}">${arrow[0]}${esc(x.title)}${arrow[1]}</a>` : '<span></span>')
    zip.file(at.html, page(e.title, `<nav class="top"><a href="../index.html">${esc(o.site.title)}</a></nav>\n<h1 class="doc-title">${esc(e.title)}</h1>\n${parts.join('\n')}\n<nav class="steps">${step(prev, ['← ', ''])}${step(next, ['', ' →'])}</nav>`, '../'))
    o.onProgress?.(++done / list.length)
  }
  const menu = (nav: PortalEntry[]): string => `<ul>${nav.map((e) => `<li>${files.has(e.key) ? `<a href="${esc(url(files.get(e.key)!.html))}">${esc(e.title)}</a>` : `<b>${esc(e.title)}</b>`}${e.children.length ? menu(e.children) : ''}</li>`).join('')}</ul>`
  zip.file('index.html', page(o.site.title, `<h1 class="doc-title">${esc(o.site.title)}</h1>\n<nav class="toc">${menu(o.site.nav)}</nav>\n${o.site.footer ? `<p>${esc(o.site.footer).replace(/\n/g, '<br>')}</p>` : ''}`))
  return { blob: await zip.generateAsync({ type: 'blob', compression: 'DEFLATE' }), name: `${safeName(o.site.title)}.zip` }
}
