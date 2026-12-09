/**
 * Plan de pages de l'impression (issue #534) : logique pure, testée sans navigateur.
 * Une diapositive par page, en 16:9 (ou le format du document) à l'échelle exacte ; avec les notes,
 * chaque page reçoit sous la diapositive ses notes. Des notes trop longues pour la zone prévue
 * continuent sur la page suivante (la diapositive est alors répétée), rien n'est coupé.
 */
export const PRINT_W = 1280
/** Hauteur de la zone de notes, en pixels CSS d'impression. */
export const NOTES_H = 460
/** Lignes de notes qui tiennent dans la zone, et caractères estimés par ligne (marge de sécurité). */
export const NOTES_LINES = 13
export const NOTES_LINE_CHARS = 100

export interface PrintPage { slideId: string; index: number; notes: string; part: number; parts: number }

export function printHeight(size: { w: number; h: number }): number {
  return Math.round((PRINT_W * size.h) / size.w)
}

/** `@page` : taille exacte, sans marge ; plus haute quand les notes sont imprimées. */
export function pageCss(size: { w: number; h: number }, withNotes: boolean): string {
  return `@page { size: ${PRINT_W}px ${printHeight(size) + (withNotes ? NOTES_H : 0)}px; margin: 0 }`
}

/** Largeur estimée en colonnes : les glyphes larges (CJK, fullwidth, emoji) comptent pour 2. */
export function textWidth(s: string): number {
  let w = 0
  for (const ch of s) {
    const c = ch.codePointAt(0) ?? 0
    const wide = (c >= 0x1100 && c <= 0x115f) || (c >= 0x2e80 && c <= 0xa4cf) || (c >= 0xac00 && c <= 0xd7a3)
      || (c >= 0xf900 && c <= 0xfaff) || (c >= 0xfe30 && c <= 0xfe6f) || (c >= 0xff00 && c <= 0xff60)
      || (c >= 0xffe0 && c <= 0xffe6) || (c >= 0x1f300 && c <= 0x1faff) || (c >= 0x20000 && c <= 0x3fffd)
    w += wide ? 2 : 1
  }
  return w
}

function linesOf(paragraph: string): number {
  return Math.max(1, Math.ceil(textWidth(paragraph) / NOTES_LINE_CHARS))
}

/** Coupe des notes en blocs qui tiennent chacun dans la zone, à la limite d'un paragraphe ou d'un mot. */
export function splitNotes(notes: string): string[] {
  const text = notes.replace(/\r\n?/g, '\n').trim()
  if (!text) return ['']
  const chunks: string[] = []
  let cur: string[] = []
  let used = 0
  const flush = () => { if (cur.length) chunks.push(cur.join('\n')); cur = []; used = 0 }
  const add = (line: string, n: number) => {
    if (used + n > NOTES_LINES) flush()
    cur.push(line)
    used += n
  }
  for (const para of text.split('\n')) {
    if (linesOf(para) <= NOTES_LINES) { add(para, linesOf(para)); continue }
    // Un paragraphe plus long qu'une page : découpé aux espaces.
    let rest = para
    const max = NOTES_LINES * NOTES_LINE_CHARS
    while (textWidth(rest) > max) {
      // Plus grand préfixe dont la largeur estimée tient dans la zone.
      let n = 0
      let w = 0
      for (const ch of rest) {
        const cw = textWidth(ch)
        if (w + cw > max) break
        w += cw
        n += ch.length
      }
      let cut = rest.lastIndexOf(' ', n)
      if (cut < n / 2) cut = n
      flush()
      chunks.push(rest.slice(0, cut).trim())
      rest = rest.slice(cut).trim()
    }
    if (rest) add(rest, linesOf(rest))
  }
  flush()
  return chunks
}

export function printPlan(slides: ReadonlyArray<{ id: string; notes: string }>, withNotes: boolean): PrintPage[] {
  const out: PrintPage[] = []
  slides.forEach((s, index) => {
    if (!withNotes) { out.push({ slideId: s.id, index, notes: '', part: 1, parts: 1 }); return }
    const chunks = splitNotes(s.notes)
    chunks.forEach((notes, i) => out.push({ slideId: s.id, index, notes, part: i + 1, parts: chunks.length }))
  })
  return out
}
