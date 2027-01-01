import type { Extension } from '@codemirror/state'
import type { EditorView } from '@codemirror/view'

type VimModule = typeof import('@replit/codemirror-vim')
let loaded: Promise<VimModule> | null = null
let ready: VimModule | null = null

/** Chargé à la première demande : qui n'utilise pas Vim ne télécharge rien. */
function load(): Promise<VimModule> {
  return loaded ??= Promise.all([import('@replit/codemirror-vim'), import('y-codemirror.next')]).then(([m, { yUndoManagerKeymap }]) => {
    // `u` et Ctrl+R passent par l'historique partagé (Yjs) : ils n'annulent que ses propres modifications.
    const run = (key: string) => yUndoManagerKeymap.find((k) => k.key === key)?.run
    const [undo, redo] = [run('Mod-z'), run('Mod-Shift-z')]
    m.CodeMirror.commands.undo = (cm: { cm6: EditorView }) => { undo?.(cm.cm6) }
    m.CodeMirror.commands.redo = (cm: { cm6: EditorView }) => { redo?.(cm.cm6) }
    // Tout est enregistré en continu : `:w` ne doit pas répondre par une erreur.
    m.Vim.defineEx('write', 'w', () => {})
    ready = m
    return m
  }).catch((e) => { loaded = null; throw e })
}

/** À placer avant les autres raccourcis de l'éditeur. */
export async function vimExtension(on: boolean): Promise<Extension> {
  if (!on) return []
  const [m, { EditorView, keymap }, { Prec }, { closeCompletion }] = await Promise.all([load(), import('@codemirror/view'), import('@codemirror/state'), import('@codemirror/autocomplete')])
  // Une suggestion ouverte ou en attente garderait Échap pour elle : un seul appui doit suffire pour revenir au mode normal.
  const escape = Prec.highest(keymap.of([{ key: 'Escape', run: (v) => { closeCompletion(v); return false } }]))
  return [escape, m.vim({ status: true }), EditorView.theme({
    '.cm-fat-cursor': { background: 'var(--accent) !important', color: 'var(--text-on-accent) !important' },
    '&:not(.cm-focused) .cm-fat-cursor': { background: 'none !important', outline: '1px solid var(--accent) !important' },
    '.cm-panels': { backgroundColor: 'var(--bg-elevated)', color: 'var(--text)', borderColor: 'var(--border)' },
    '.cm-vim-panel': { fontFamily: 'var(--font-mono, ui-monospace, monospace)', fontSize: 'var(--fs-sm)', color: 'var(--text)' },
    '.cm-vim-panel input': { color: 'var(--text)' },
  })]
}

/** Échap revient d'abord au mode normal : la cellule d'un notebook ne se quitte qu'ensuite. */
export function vimHandlesEscape(view: EditorView): boolean {
  const vim = ready?.getCM(view)?.state.vim
  return !!vim && (vim.insertMode || vim.visualMode || !!vim.inputState?.keyBuffer?.length)
}
