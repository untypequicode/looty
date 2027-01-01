/** Aperçu synchronisé d'un projet Typst : correspondance entre lignes des sources et endroits du PDF. Calculs purs. */
export interface TypstPosition {
  file: string
  line: number
  page: number
  /** Points depuis le haut de la page. */
  y: number
}

/** Endroit du PDF de la ligne `line`, sinon du texte qui la précède dans le fichier, sinon du premier qui la suit. */
export function placeOfLine(positions: readonly TypstPosition[], file: string, line: number): TypstPosition | null {
  let before: TypstPosition | null = null
  let after: TypstPosition | null = null
  for (const p of positions) {
    if (p.file !== file) continue
    // Une ligne reprise ailleurs (sommaire, en-tête) : sa dernière place est celle du texte lui-même.
    if (p.line <= line) { if (!before || p.line >= before.line) before = p }
    else if (!after || p.line < after.line) after = p
  }
  return before ?? after
}

/** Ligne de source du texte affiché à la hauteur `y` d'une page : le dernier commencé au-dessus, sinon le premier de la page. */
export function lineAtPlace(positions: readonly TypstPosition[], page: number, y: number): TypstPosition | null {
  let above: TypstPosition | null = null
  let below: TypstPosition | null = null
  for (const p of positions) {
    if (p.page !== page) continue
    if (p.y <= y) { if (!above || p.y > above.y) above = p }
    else if (!below || p.y < below.y) below = p
  }
  return above ?? below
}
