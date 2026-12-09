import type * as Y from 'yjs'
import { fragmentText, readSlide, readSource, readTable, slideIds, textOf } from './model.ts'

/**
 * Aperçu de la première diapositive pour les listes de pages et les résultats de recherche (issue #549,
 * ADR 0023). Comme l'aperçu des canevas, c'est un SVG produit par le navigateur de la personne qui modifie
 * (même rendu inerte que l'export, voir exportImage.ts), enregistré avec la page et chargé à la demande par
 * les listes : aucune connexion de collaboration n'est ouverte pour un élément de liste.
 * Ce module ne contient que la logique pure : quand régénérer, et comment afficher.
 */

/** Taille maximale du SVG enregistré (le serveur refuse au-delà de 600 000 caractères). */
export const PREVIEW_MAX = 550_000
/** Délai de calme avant de régénérer l'aperçu après une modification. */
export const PREVIEW_DELAY = 4000

/**
 * Empreinte de ce que montre la première diapositive : sa mise en page, ses éléments, leurs textes,
 * tableaux et sources. Deux états de même empreinte donnent le même aperçu ; modifier une autre
 * diapositive ne la change pas. Vide : la présentation n'a pas de diapositive.
 */
export function firstSlideSignature(doc: Y.Doc): string {
  const id = slideIds(doc)[0]
  const slide = id ? readSlide(doc, id) : null
  if (!slide) return ''
  const texts = slide.elements.map((e) => {
    if (e.type === 'text') { const f = textOf(doc, id!, e.id); return f ? fragmentText(f) : '' }
    if (e.type === 'table') return JSON.stringify(readTable(doc, id!, e.id))
    if (e.type === 'code' || e.type === 'math') return readSource(doc, id!, e.id)
    return ''
  })
  return JSON.stringify([slide.id, slide.background, slide.layout, slide.elements, texts])
}

/** Doit-on régénérer l'aperçu ? `saved` : empreinte du dernier aperçu connu (null : aucun connu). */
export function previewDue(signature: string, saved: string | null): boolean {
  return signature !== '' && signature !== saved
}

/** Un aperçu n'a de sens que si la première diapositive montre quelque chose. */
export function hasContent(doc: Y.Doc): boolean {
  const id = slideIds(doc)[0]
  return !!id && (readSlide(doc, id)?.elements.length ?? 0) > 0
}

/** SVG choisi parmi ses variantes (avec polices, sans polices) : la première qui tient, sinon rien. */
export function fitPreview(variants: readonly string[], max = PREVIEW_MAX): string {
  return variants.find((v) => v.length <= max) ?? ''
}

/** Source d'une balise <img> (le SVG n'est jamais injecté dans la page : ses scripts resteraient inertes). */
export const previewSrc = (svg: string | null | undefined): string => (svg ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}` : '')
