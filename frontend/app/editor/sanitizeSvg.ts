import DOMPurify from 'dompurify'
import { stripCssUrls, stripCssUrlsKeepFonts } from './svgCss.ts'

/**
 * SVG de Mermaid (mode strict) nettoyé une seconde fois : ni script, ni objet ou cadre incorporé, ni lien,
 * et un CSS qui ne charge rien d'extérieur. Module à part (sans dépendance lourde) pour être testé avec un DOM.
 */
export function sanitizeSvg(svg: string): string {
  return serialize(clean(svg, stripCssUrls))
}

/**
 * SVG de D2 : même nettoyage, et aucune image d'un autre site (`icon: https://…` enverrait l'adresse du lecteur).
 * `edge` : couleur des liens, que D2 confond avec celle des contours.
 */
export function sanitizeD2(svg: string, edge: string): { svg: string; blocked: boolean } {
  const frag = clean(svg, stripCssUrlsKeepFonts)
  let blocked = false
  frag.querySelectorAll('image, feImage, img').forEach((el) => {
    const src = el.getAttribute('href') ?? el.getAttribute('xlink:href') ?? el.getAttribute('src') ?? ''
    if (/^(data:image\/|\/uploads\/[^\\\s]*$)/i.test(src) && !el.getAttribute('srcset')) return
    blocked = true
    el.remove()
  })
  const root = frag.querySelector('svg')
  const box = root?.getAttribute('viewBox')?.split(/\s+/)
  if (root && box?.length === 4) {
    // Comme Mermaid : taille naturelle, réduite si la place manque.
    root.setAttribute('width', '100%')
    root.setAttribute('style', `max-width: ${Number(box[2]) || 0}px`)
    // Les règles `svg { height: auto }` des pages ne doivent pas atteindre les SVG imbriqués.
    root.querySelectorAll('svg').forEach((el) => {
      const [w, h] = [Number(el.getAttribute('width')), Number(el.getAttribute('height'))]
      if (w && h) el.setAttribute('style', `width: ${w}px; height: ${h}px; max-width: none`)
    })
    const css = root.querySelector('style')
    const scope = /(?:^|\s)(d2-\d+)(?:\s|$)/.exec(root.querySelector('svg')?.getAttribute('class') ?? '')?.[1]
    if (css && scope && /^#[0-9a-f]{6}$/i.test(edge)) css.textContent += `.${scope} .connection.stroke-B1{stroke:${edge}}.${scope} .connection.fill-B1{fill:${edge}}`
  }
  return { svg: serialize(frag), blocked }
}

function clean(svg: string, css: (s: string) => string): DocumentFragment {
  const frag = DOMPurify.sanitize(svg, {
    USE_PROFILES: { svg: true, svgFilters: true, html: true },
    ADD_TAGS: ['foreignobject'],
    ADD_ATTR: ['dominant-baseline'],
    FORBID_TAGS: ['script', 'iframe', 'object', 'embed', 'form', 'input', 'button', 'a'],
    FORBID_ATTR: ['onload', 'onclick', 'onerror', 'background'],
    RETURN_DOM_FRAGMENT: true,
  }) as DocumentFragment
  // Le CSS ne charge rien d'extérieur : ni `@import`, ni `url(http…)` (balises <style>, attributs style, fill, filter…).
  frag.querySelectorAll('style').forEach((s) => { s.textContent = css(s.textContent ?? '') })
  frag.querySelectorAll('*').forEach((el) => {
    for (const a of [...el.attributes]) {
      if (a.name === 'style' || /^(fill|stroke|filter|mask|clip-path|marker(-\w+)?|cursor)$/i.test(a.name)) a.value = stripCssUrls(a.value)
    }
  })
  return frag
}

function serialize(frag: DocumentFragment): string {
  const box = document.createElement('div')
  box.append(frag)
  return box.innerHTML
}
