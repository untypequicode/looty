import { StreamLanguage, type StreamParser, type StringStream } from '@codemirror/language'
import { autocompletion, snippetCompletion, type Completion, type CompletionContext } from '@codemirror/autocomplete'

/**
 * Coloration et complétion des fichiers Typst. Trois modes s'emboîtent : le texte (`markup`), le code après `#` (`code`)
 * et les formules entre `$` (`math`) ; `call` suit une valeur appelée dans le texte (`#figure(…)[…]`).
 */
interface Frame { mode: 'markup' | 'code' | 'math' | 'call'; close?: string; /** Instruction sans accolade : finit avec la ligne. */ line?: boolean }
export interface TypstState { stack: Frame[]; comment: number; raw: number; string: boolean; heading: boolean; strong: boolean; emph: boolean }

const KEYWORDS = /^(let|set|show|import|include|if|else|for|while|in|and|or|not|as|return|break|continue|context)(?![\w-])/
const STATEMENTS = /^(let|set|show|import|include|if|for|while|return|context)$/
const ATOMS = /^(none|auto|true|false)(?![\w-])/
const NUMBER = /^\d+(\.\d+)?(e[+-]?\d+)?(pt|mm|cm|in|em|fr|deg|rad|%)?/
const IDENT = /^[\p{L}_][\p{L}\p{N}_-]*/u

const top = (s: TypstState) => s.stack[s.stack.length - 1]!

/** Commun à tous les modes : commentaires, chaînes et texte brut ouverts sur une ligne précédente. */
function pending(stream: StringStream, s: TypstState): string | null {
  if (s.comment) {
    while (!stream.eol()) {
      if (stream.match('*/')) { if (!--s.comment) break } else if (stream.match('/*')) s.comment++
      else stream.next()
    }
    return 'comment'
  }
  if (s.raw) {
    const fence = '`'.repeat(s.raw)
    while (!stream.eol()) { if (stream.match(fence)) { s.raw = 0; break } stream.next() }
    return 'monospace'
  }
  if (s.string) {
    while (!stream.eol()) {
      const c = stream.next()
      if (c === '\\') stream.next()
      else if (c === '"') { s.string = false; break }
    }
    return 'string'
  }
  return null
}

function opening(stream: StringStream, s: TypstState): string | null {
  if (stream.match('//')) { stream.skipToEnd(); return 'comment' }
  if (stream.match('/*')) { s.comment = 1; return pending(stream, s) }
  const raw = stream.match(/^`+/) as RegExpMatchArray | null
  if (raw) {
    // Deux accents graves : texte brut vide.
    if (raw[0].length !== 2) { s.raw = raw[0].length; pending(stream, s) }
    return 'monospace'
  }
  return null
}

function hash(stream: StringStream, s: TypstState): string {
  const kw = stream.match(KEYWORDS) as RegExpMatchArray | null
  if (kw) {
    if (STATEMENTS.test(kw[1]!)) s.stack.push({ mode: 'code', line: true })
    return 'keyword'
  }
  if (stream.match(ATOMS)) return 'atom'
  const fn = stream.match(IDENT)
  s.stack.push({ mode: 'call' })
  return fn ? 'macroName' : 'operator'
}

function bracket(stream: StringStream, s: TypstState): string | null {
  if (stream.eat('(')) { s.stack.push({ mode: 'code', close: ')' }); return 'bracket' }
  if (stream.eat('{')) { s.stack.push({ mode: 'code', close: '}' }); return 'bracket' }
  if (stream.eat('[')) { s.stack.push({ mode: 'markup', close: ']' }); return 'bracket' }
  if (stream.eat('$')) { s.stack.push({ mode: 'math', close: '$' }); return 'keyword' }
  return null
}

function markup(stream: StringStream, s: TypstState): string | null {
  const f = top(s)
  if (f.close && stream.eat(f.close)) { s.stack.pop(); return 'bracket' }
  // Une adresse n'ouvre pas de commentaire avec son `//`.
  if (stream.match(/^https?:\/\/[^\s\])]+/)) return 'link'
  const open = opening(stream, s)
  if (open) return open
  if (/^\s*$/.test(stream.string.slice(0, stream.start))) {
    if (stream.match(/^=+(?=\s)/)) { s.heading = true; return 'heading' }
    if (stream.match(/^([-+/]|\d+\.)(?=\s)/)) return 'keyword'
  }
  if (stream.eat('\\')) { stream.next(); return 'escape' }
  if (stream.eat('#')) return hash(stream, s)
  if (stream.eat('$')) { s.stack.push({ mode: 'math', close: '$' }); return 'keyword' }
  if (stream.match(/^<[\w:.-]+>/)) return 'labelName'
  if (stream.match(/^@[\w-]+([:.][\w-]+)*/)) return 'labelName'
  if (stream.eat('*')) { s.strong = !s.strong; return 'strong' }
  if (stream.eat('_')) { s.emph = !s.emph; return 'emphasis' }
  // Un mot d'un bloc : `_` et `*` n'ont pas de sens à l'intérieur.
  if (!stream.match(/^[\p{L}\p{N}]+([_*]+[\p{L}\p{N}]+)*/u)) stream.next()
  return s.heading ? 'heading' : s.strong ? 'strong' : s.emph ? 'emphasis' : null
}

function code(stream: StringStream, s: TypstState): string | null {
  const f = top(s)
  if (f.close && stream.eat(f.close)) { s.stack.pop(); return 'bracket' }
  // `[#set text(red)]` : le crochet du bloc termine aussi l'instruction.
  if (f.line && /[\])}]/.test(stream.peek() ?? '')) { s.stack.pop(); return null }
  if (f.line && stream.eat(';')) { s.stack.pop(); return null }
  const open = opening(stream, s)
  if (open) return open
  if (stream.eat('"')) { s.string = true; return pending(stream, s) }
  const b = bracket(stream, s)
  if (b) return b
  if (stream.match(KEYWORDS)) return 'keyword'
  if (stream.match(ATOMS)) return 'atom'
  if (stream.match(NUMBER)) return 'number'
  if (stream.match(/^<[\w:.-]+>/)) return 'labelName'
  if (stream.match(IDENT)) return /^[([]/.test(stream.string.slice(stream.pos)) ? 'macroName' : stream.match(/^\s*:/, false) ? 'propertyName' : 'variableName'
  stream.next()
  return 'operator'
}

function math(stream: StringStream, s: TypstState): string | null {
  if (stream.eat('$')) { s.stack.pop(); return 'keyword' }
  const open = opening(stream, s)
  if (open) return open
  if (stream.eat('"')) { s.string = true; return pending(stream, s) }
  if (stream.eat('\\')) { stream.next(); return 'escape' }
  if (stream.eat('#')) return hash(stream, s)
  if (stream.match(/^\p{L}[\p{L}\p{N}]+(\.\p{L}+)*/u)) return 'macroName'
  if (stream.match(/^\d+(\.\d+)?/)) return 'number'
  return /[\p{L}]/u.test(stream.next() ?? '') ? 'variableName' : 'operator'
}

/** Une instruction sans accolade et une valeur appelée finissent avec leur ligne, un titre aussi. */
function newLine(s: TypstState) {
  s.heading = false
  while (!s.comment && !s.raw && !s.string && (top(s).line || top(s).mode === 'call')) s.stack.pop()
}

export const typstParser: StreamParser<TypstState> = {
  name: 'typst',
  startState: () => ({ stack: [{ mode: 'markup' }], comment: 0, raw: 0, string: false, heading: false, strong: false, emph: false }),
  copyState: (s) => ({ ...s, stack: s.stack.map((f) => ({ ...f })) }),
  // Une ligne vide sépare les paragraphes : une marque oubliée ne colore pas la suite.
  blankLine: (s) => { newLine(s); s.strong = s.emph = false },
  token(stream, s) {
    if (stream.sol()) newLine(s)
    const open = pending(stream, s)
    if (open) return open
    if (top(s).mode === 'call') {
      const b = /[([]/.test(stream.peek() ?? '') ? bracket(stream, s) : stream.peek() === '{' && stream.string[stream.start - 1] === '#' ? bracket(stream, s) : null
      if (b) return b
      if (stream.match(/^\.[\p{L}_][\p{L}\p{N}_-]*/u)) return 'macroName'
      s.stack.pop()
    }
    if (stream.eatSpace()) return null
    const { mode } = top(s)
    return mode === 'code' ? code(stream, s) : mode === 'math' ? math(stream, s) : markup(stream, s)
  },
  languageData: { commentTokens: { line: '//', block: { open: '/*', close: '*/' } }, closeBrackets: { brackets: ['(', '[', '{', '"', '$'] } },
}
export const typstLanguage = StreamLanguage.define(typstParser)

export const isTypstPath = (path: string) => /\.typ$/i.test(path)

/** Fonctions et instructions courantes ; `#{}` marque les champs parcourus avec Tab. */
const SNIPPETS: [label: string, template: string][] = [
  ['let', 'let #{nom} = #{}'], ['set', 'set #{}(#{})'], ['show', 'show #{}: #{}'], ['import', 'import "#{}": #{*}'], ['include', 'include "#{}"'],
  ['if', 'if #{} [\n\t#{}\n]'], ['for', 'for #{x} in #{} [\n\t#{}\n]'], ['context', 'context #{}'],
  ['figure', 'figure(\n\t#{},\n\tcaption: [#{}],\n) <#{}>'], ['image', 'image("#{}", width: #{80%})'], ['table', 'table(\n\tcolumns: #{2},\n\t#{}\n)'],
  ['bibliography', 'bibliography("#{refs.bib}")'], ['cite', 'cite(<#{}>)'], ['ref', 'ref(<#{}>)'], ['link', 'link("#{}")[#{}]'], ['footnote', 'footnote[#{}]'],
  ['outline', 'outline()'], ['pagebreak', 'pagebreak()'], ['align', 'align(#{center})[#{}]'], ['grid', 'grid(\n\tcolumns: #{(1fr, 1fr)},\n\tgutter: #{1em},\n\t#{}\n)'],
  ['block', 'block[#{}]'], ['box', 'box[#{}]'], ['rect', 'rect[#{}]'], ['stack', 'stack(#{})'], ['columns', 'columns(#{2})[#{}]'], ['pad', 'pad(#{})[#{}]'], ['place', 'place(#{})[#{}]'],
  ['text', 'text(#{})[#{}]'], ['emph', 'emph[#{}]'], ['strong', 'strong[#{}]'], ['underline', 'underline[#{}]'], ['highlight', 'highlight[#{}]'], ['smallcaps', 'smallcaps[#{}]'], ['raw', 'raw("#{}")'],
  ['h', 'h(#{1em})'], ['v', 'v(#{1em})'], ['lorem', 'lorem(#{50})'], ['quote', 'quote(block: true)[#{}]'], ['enum', 'enum(#{})'], ['list', 'list(#{})'], ['heading', 'heading(level: #{1})[#{}]'],
  ['page', 'page(#{})'], ['par', 'par(#{})'], ['document', 'document(title: [#{}])'], ['counter', 'counter(#{page})'], ['datetime.today', 'datetime.today()'],
]
const codeOptions: Completion[] = SNIPPETS.map(([label, template]) => snippetCompletion(template, { label, type: /^(let|set|show|import|include|if|for|context)$/.test(label) ? 'keyword' : 'function' }))

const MATH = ('alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi pi rho sigma tau phi chi psi omega Gamma Delta Theta Lambda Xi Pi Sigma Phi Psi Omega '
  + 'sum product integral infinity partial nabla in in.not subset subset.eq supset union sect emptyset forall exists arrow.r arrow.l arrow.r.double arrow.l.r.double '
  + 'approx equiv prop times dot.op plus.minus dots.h dots.v dots.down RR NN ZZ QQ CC sin cos tan log ln exp lim max min sup inf det dim ker quad').split(' ')
const mathOptions: Completion[] = [
  ...([['frac', 'frac(#{}, #{})'], ['sqrt', 'sqrt(#{})'], ['root', 'root(#{3}, #{})'], ['vec', 'vec(#{})'], ['mat', 'mat(#{1}, #{2}; #{3}, #{4})'], ['cases', 'cases(\n\t#{} "si" #{},\n\t#{} "sinon",\n)'],
    ['binom', 'binom(#{n}, #{k})'], ['hat', 'hat(#{})'], ['tilde', 'tilde(#{})'], ['overline', 'overline(#{})'], ['underbrace', 'underbrace(#{}, #{})'], ['bold', 'bold(#{})'], ['cal', 'cal(#{})'],
    ['abs', 'abs(#{})'], ['norm', 'norm(#{})']] as const).map(([label, template]) => snippetCompletion(template, { label, type: 'function' })),
  ...MATH.map((label): Completion => ({ label, type: 'constant' })),
]

/** Mode à la position du curseur : l'analyse reprend au début du fichier, borné par la taille des fichiers texte. */
export function typstModeAt(before: string): Frame['mode'] {
  const s = typstParser.startState!(2)
  for (const line of before.split('\n')) {
    if (!line) { typstParser.blankLine!(s, 2); continue }
    const stream = new LineStream(line) as unknown as StringStream
    while (!stream.eol()) { stream.start = stream.pos; typstParser.token(stream, s) }
  }
  return s.comment || s.raw || s.string ? 'markup' : top(s).mode
}

class LineStream {
  pos = 0
  start = 0
  string: string
  constructor(line: string) { this.string = line }
  sol() { return this.pos === 0 }
  eol() { return this.pos >= this.string.length }
  peek() { return this.string.charAt(this.pos) || undefined }
  next() { return this.eol() ? undefined : this.string.charAt(this.pos++) }
  eat(c: string) { if (this.peek() !== c) return undefined; this.pos++; return c }
  eatSpace() { const from = this.pos; while (/\s/.test(this.peek() ?? '')) this.pos++; return this.pos > from }
  skipToEnd() { this.pos = this.string.length }
  match(p: string | RegExp, consume = true) {
    const rest = this.string.slice(this.pos)
    if (typeof p === 'string') { if (!rest.startsWith(p)) return null; if (consume) this.pos += p.length; return true }
    const m = rest.match(p)
    if (!m || m.index) return null
    if (consume) this.pos += m[0].length
    return m
  }
}

function source(ctx: CompletionContext) {
  const word = ctx.matchBefore(/#?[\p{L}][\p{L}\p{N}.-]*|#/u)
  if (!word && !ctx.explicit) return null
  const from = word?.from ?? ctx.pos
  const hashed = word?.text.startsWith('#')
  const mode = hashed ? 'code' : typstModeAt(ctx.state.sliceDoc(0, from))
  if (mode === 'markup' || mode === 'call') return null
  // Une seule lettre dans une formule est une variable.
  if (mode === 'math' && !ctx.explicit && (word?.text.length ?? 0) < 2) return null
  return { from: hashed ? from + 1 : from, options: mode === 'math' ? mathOptions : codeOptions, validFor: /^[\p{L}\p{N}.-]*$/u }
}
export const typstAutocomplete = autocompletion({ override: [source], activateOnTyping: true })
