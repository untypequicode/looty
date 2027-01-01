import { HighlightStyle } from '@codemirror/language'
import { tags as t } from '@lezer/highlight'

/** Coloration des fichiers de code avec les jetons du thème : le style par défaut de CodeMirror est illisible en sombre. */
export const codeHighlight = HighlightStyle.define([
  { tag: t.meta, color: 'var(--code-number)' },
  { tag: [t.keyword, t.tagName], color: 'var(--code-keyword)' },
  { tag: [t.string, t.special(t.string), t.regexp, t.inserted, t.typeName, t.className, t.namespace], color: 'var(--code-string)' },
  { tag: [t.number, t.bool, t.atom, t.null, t.labelName, t.escape, t.url], color: 'var(--code-number)' },
  { tag: [t.propertyName, t.attributeName, t.definition(t.variableName), t.special(t.variableName)], color: 'var(--code-variable)' },
  { tag: [t.macroName, t.function(t.variableName), t.function(t.propertyName)], color: 'var(--code-function)' },
  { tag: t.comment, color: 'var(--code-comment)', fontStyle: 'italic' },
  { tag: [t.deleted, t.invalid], color: 'var(--code-deletion)' },
  { tag: t.heading, fontWeight: 'bold' },
  { tag: t.strong, fontWeight: 'bold' },
  { tag: t.emphasis, fontStyle: 'italic' },
  { tag: t.strikethrough, textDecoration: 'line-through' },
  { tag: t.link, textDecoration: 'underline' },
])
