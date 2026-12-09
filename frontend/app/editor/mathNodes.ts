import { Node, mergeAttributes, InputRule, PasteRule } from '@tiptap/core'
import { Fragment, type Schema } from '@tiptap/pm/model'
import { nodeSource, sourceJSON, sourceNodeView, sourceSpec, sourceText } from './source'
import MathBlockView from '~/components/editor/MathBlockView.vue'
import MathInlineView from '~/components/editor/MathInlineView.vue'

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    math: { insertMathBlock: (latex?: string) => ReturnType; insertMathInline: (latex?: string) => ReturnType }
  }
}

/**
 * Ancien attribut de source : seulement lu (documents Yjs pas encore convertis), jamais écrit
 * dans le HTML ; le HTML garde son format (attribut `latex` calculé depuis le texte).
 */
const legacySource = (name: string) => ({ [name]: { default: '', parseHTML: () => '', rendered: false } })
/** Analyse du HTML (ancien comme nouveau) : la source est dans l'attribut `latex`. */
const latexContent = (el: globalThis.Node | string, schema: Schema) =>
  Fragment.from(sourceText(schema, typeof el === 'string' ? '' : (el as HTMLElement).getAttribute('latex') ?? ''))

/** Formule mathématique en bloc ($$...$$). La source LaTeX est le texte du nœud (collaboratif). */
export const MathBlock = Node.create({
  name: 'mathBlock',
  group: 'block',
  ...sourceSpec,
  draggable: true,
  addAttributes() {
    return legacySource('latex')
  },
  parseHTML() {
    return [{ tag: 'div[data-type="math-block"]', getContent: latexContent }]
  },
  renderHTML({ HTMLAttributes, node }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-type': 'math-block', latex: nodeSource(node) })]
  },
  addNodeView() {
    return sourceNodeView(MathBlockView)
  },
  addCommands() {
    return {
      insertMathBlock: (latex = '') => ({ commands }) => commands.insertContent({ type: this.name, content: sourceJSON(latex) }),
    }
  },
  addInputRules() {
    return [
      new InputRule({
        find: /^\$\$\s$/,
        handler: ({ state, range }) => {
          state.tr.replaceRangeWith(range.from - 1, range.to, this.type.create())
        },
      }),
    ]
  },
  addPasteRules() {
    return [new PasteRule({
      find: /\$\$([^$]+)\$\$/g,
      handler: ({ state, range, match }) => {
        state.tr.replaceWith(range.from, range.to, this.type.create(null, sourceText(state.schema, match[1]!.trim())))
      },
    })]
  },
})

/** Formule en ligne ($...$). */
export const MathInline = Node.create({
  name: 'mathInline',
  group: 'inline',
  inline: true,
  ...sourceSpec,
  addAttributes() {
    return legacySource('latex')
  },
  parseHTML() {
    return [{ tag: 'span[data-type="math-inline"]', getContent: latexContent }]
  },
  renderHTML({ HTMLAttributes, node }) {
    return ['span', mergeAttributes(HTMLAttributes, { 'data-type': 'math-inline', latex: nodeSource(node) })]
  },
  addNodeView() {
    return sourceNodeView(MathInlineView)
  },
  addCommands() {
    return {
      insertMathInline: (latex = '') => ({ commands }) => commands.insertContent({ type: this.name, content: sourceJSON(latex) }),
    }
  },
  addInputRules() {
    return [
      new InputRule({
        find: /(?:^|[^$])\$([^$\s][^$]*?)\$$/,
        handler: ({ state, range, match }) => {
          // Le « $ » final n'est pas encore dans le document : on retrouve le « $ » ouvrant
          // dans le texte déjà saisi pour le remplacer, lui aussi, par la formule.
          const typed = state.doc.textBetween(range.from, range.to, undefined, '￼')
          const open = typed.lastIndexOf('$' + match[1]!)
          const start = open >= 0 ? range.from + open : range.to - match[1]!.length - 1
          state.tr.replaceWith(start, range.to, this.type.create(null, sourceText(state.schema, match[1]!)))
        },
      }),
    ]
  },
})
