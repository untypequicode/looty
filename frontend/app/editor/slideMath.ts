import { InputRule, PasteRule } from '@tiptap/core'
import { MathBlock, MathInline } from './mathNodes'
import { sourceText } from './source'
import { BLOCK_TYPED, INLINE_PASTED, INLINE_TYPED } from '../slides/mathSyntax'

/**
 * Formules du texte d'une diapositive (#554) : les mêmes nœuds, vues et saisie LaTeX que les pages
 * (MathInline, MathBlock), avec des règles de frappe plus prudentes (voir `slides/mathSyntax.ts`).
 */

export const SlideMathInline = MathInline.extend({
  addInputRules() {
    return [
      new InputRule({
        find: INLINE_TYPED,
        handler: ({ state, range, match }) => {
          // Le « $ » final n'est pas encore dans le document : on retrouve le « $ » ouvrant dans le texte
          // déjà saisi pour le remplacer, lui aussi, par la formule.
          const typed = state.doc.textBetween(range.from, range.to, undefined, '￼')
          const open = typed.lastIndexOf('$' + match[1]!)
          const start = open >= 0 ? range.from + open : range.to - match[1]!.length - 1
          state.tr.replaceWith(start, range.to, this.type.create(null, sourceText(state.schema, match[1]!)))
        },
      }),
    ]
  },
  addPasteRules() {
    return [new PasteRule({
      find: INLINE_PASTED,
      handler: ({ state, range, match }) => {
        state.tr.replaceWith(range.from, range.to, this.type.create(null, sourceText(state.schema, match[1]!)))
      },
    })]
  },
})

/** `$$…$$` seul sur une ligne devient une formule en bloc ; `$$ ` ouvre une formule vide (comme dans les pages). */
export const SlideMathBlock = MathBlock.extend({
  addInputRules() {
    const parent = this.parent?.() ?? []
    return [
      ...parent,
      new InputRule({
        find: BLOCK_TYPED,
        handler: ({ state, range, match }) => {
          const $to = state.doc.resolve(range.to)
          // Le « $$ » final n'est pas encore là ; la ligne ne doit rien contenir d'autre, avant ni après.
          if ($to.parentOffset !== $to.parent.content.size || range.from !== $to.start()) return null
          state.tr.replaceRangeWith(range.from - 1, range.to, this.type.create(null, sourceText(state.schema, match[1]!.trim())))
        },
      }),
    ]
  },
  addPasteRules() {
    return [new PasteRule({
      find: /\$\$([^$]*[^$\s])\$\$/g,
      handler: ({ state, range, match }) => {
        const $from = state.doc.resolve(range.from)
        if ($from.parent.textContent !== match[0] || range.from !== $from.start()) return null
        state.tr.replaceRangeWith(range.from - 1, range.to, this.type.create(null, sourceText(state.schema, match[1]!.trim())))
      },
    })]
  },
})
