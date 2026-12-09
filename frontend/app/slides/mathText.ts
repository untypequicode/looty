import { shallowRef } from 'vue'
import { ensureMhchem, renderMath, scopeBuilder } from '../editor/latex'
import { workspacePreamble } from '../editor/mathScope'
import { mathSourceHtml, type MathHtml } from './render'

/**
 * Formules du texte d'une diapositive (#554) : même rendu que les pages (KaTeX et ses macros, chargés à la
 * demande). Tant que KaTeX n'est pas là, la source LaTeX s'affiche (`.sm-pending`) puis le rendu la remplace
 * (`mathVersion` relance les vues qui l'ont lue). Une source invalide reste du texte, sans message technique.
 */
type Katex = { renderToString: (s: string, o: object) => string }
let lib: Katex | null = null
let loading: Promise<void> | null = null
/** Incrémenté quand KaTeX (ou mhchem) vient d'arriver : les rendus qui l'ont lu sont à refaire. */
export const mathVersion = shallowRef(0)

function ensureKatex(): void {
  if (lib || loading) return
  loading = Promise.all([import('katex'), import('katex/dist/katex.min.css')])
    .then(([m]) => { lib = (m.default ?? m) as unknown as Katex; mathVersion.value++ })
    .catch(() => { loading = null })
}

/**
 * Rendeur de formules pour un texte : les `\newcommand` d'une formule servent aux suivantes du même texte
 * (comme dans une page), après le préambule de l'espace. À créer pour chaque rendu d'un texte.
 */
export function slideMathRenderer(): MathHtml {
  void mathVersion.value
  const base = scopeBuilder().next(workspacePreamble.value)
  const builder = scopeBuilder(base.macros, base.needsMhchem)
  return (src, display) => {
    const scope = builder.next(src)
    // Déclarations seules (\newcommand…) : rien à voir sur la diapositive.
    if (!scope.parsed.rest && !scope.parsed.error && scope.parsed.statements.length) return ''
    if (!lib) {
      ensureKatex()
      return mathSourceHtml(src, display).replace('class="sm-src"', 'class="sm-src sm-pending"')
    }
    if (scope.needsMhchem) void ensureMhchem(() => { mathVersion.value++ })
    const r = renderMath(lib, src, scope, display)
    if (!r.html) return mathSourceHtml(src, display)
    return display ? `<div class="sm-display">${r.html}</div>` : `<span class="sm-math">${r.html}</span>`
  }
}
