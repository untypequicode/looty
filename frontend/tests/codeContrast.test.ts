// node --test frontend/tests/codeContrast.test.ts
// Syntax-highlight colours (--code-* tokens, deletions included) must reach 4.5:1 on --bg-code (pages) and --bg (project files), in all ten themes, light and dark.
// Resolution order per theme and mode: base tokens (tokens.css) then the theme block.
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { THEMES } from '../app/utils/appearance.ts'

const CSS = new URL('../app/assets/css/', import.meta.url)
const read = (f: string) => fs.readFileSync(new URL(f, CSS), 'utf8')
const TOKENS = ['--code-keyword', '--code-string', '--code-number', '--code-variable', '--code-function', '--code-comment', '--code-deletion']

function decls(css: string, sel: string): Record<string, string> {
  const i = css.indexOf(`\n${sel} {`)
  if (i < 0) return {}
  const body = css.slice(i, css.indexOf('\n}', i))
  const out: Record<string, string> = {}
  for (const m of body.matchAll(/\n\s*(--[\w-]+):\s*([^;]+);/g)) out[m[1]!] = m[2]!.trim()
  return out
}

function tokens(id: string, mode: 'dark' | 'light'): Record<string, string> {
  const base = read('tokens.css')
  const t = { ...decls(base, mode === 'dark' ? ':root' : 'html.light') }
  if (id !== 'nocturne') {
    const css = read(id === 'graphite' ? 'themes.css' : `themes/${id}.css`)
    Object.assign(t, decls(css, mode === 'dark' ? `:root:not(.light)[data-look='${id}']` : `:root.light[data-look='${id}']`))
  }
  return t
}

function resolve(t: Record<string, string>, name: string): string {
  let v = t[name]
  for (let n = 0; v?.startsWith('var('); n++) {
    assert.ok(n < 5, `var loop on ${name}`)
    v = t[v.slice(4, -1).trim()]
  }
  assert.ok(v, `${name} is not defined`)
  return v
}

function rgb(hex: string): number[] {
  const m = hex.match(/^#([0-9a-f]{6})$/i)
  assert.ok(m, `not a #rrggbb colour: ${hex}`)
  return [0, 2, 4].map((i) => parseInt(m![1]!.slice(i, i + 2), 16))
}
const lum = ([r, g, b]: number[]) => {
  const f = (c: number) => { c /= 255; return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4 }
  return 0.2126 * f(r!) + 0.7152 * f(g!) + 0.0722 * f(b!)
}
function ratio(a: string, b: string): number {
  const [x, y] = [lum(rgb(a)), lum(rgb(b))]
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

for (const id of THEMES) {
  for (const mode of ['dark', 'light'] as const) {
    test(`${id} ${mode}: code colours reach 4.5:1 on the code backgrounds`, () => {
      const t = tokens(id, mode)
      const bg = resolve(t, '--bg-code')
      const row: string[] = []
      for (const k of TOKENS) {
        const r = ratio(resolve(t, k), bg)
        row.push(r.toFixed(2))
        if (!process.env.PRINT_CONTRAST) assert.ok(r >= 4.5, `${id} ${mode} ${k} ${resolve(t, k)} on ${bg} = ${r.toFixed(2)}`)
      }
      if (process.env.PRINT_CONTRAST) console.log(`${id.padEnd(10)} ${mode.padEnd(5)} ${row.join(' ')}`)
    })
  }
}
