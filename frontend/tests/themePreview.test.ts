// node --test frontend/tests/themePreview.test.ts
// The appearance picker previews must match the theme files: background, sidebar, card, text and accent per mode.
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { THEME_PREVIEW } from '../app/utils/themePreview.ts'
import { THEMES } from '../app/utils/appearance.ts'

const CSS = new URL('../app/assets/css/', import.meta.url)
const read = (f: string) => fs.readFileSync(new URL(f, CSS), 'utf8')
const KEYS = ['--bg', '--bg-sidebar', '--bg-card', '--text', '--accent']

function block(css: string, sel: string): string[] {
  const i = css.indexOf(`${sel} {`)
  assert.ok(i >= 0, `missing block ${sel}`)
  const body = css.slice(i, css.indexOf('}', i))
  return KEYS.map((k) => body.match(new RegExp(`\\n\\s*${k}:\\s*([^;]+);`))?.[1]?.trim().toLowerCase() ?? '')
}

function fromFiles(id: string) {
  if (id === 'nocturne') {
    const tok = read('tokens.css')
    return { dark: block(tok, ':root'), light: block(tok, 'html.light') }
  }
  const css = read(id === 'graphite' ? 'themes.css' : `themes/${id}.css`)
  return { dark: block(css, `:root:not(.light)[data-look='${id}']`), light: block(css, `:root.light[data-look='${id}']`) }
}

test('every theme has a preview', () => {
  assert.deepEqual(Object.keys(THEME_PREVIEW).sort(), [...THEMES].sort())
})

for (const id of THEMES) {
  test(`the ${id} preview matches its theme file`, () => {
    const p = THEME_PREVIEW[id]
    const want = fromFiles(id)
    if (process.env.PRINT_PREVIEW) console.log(id, JSON.stringify(want))
    assert.deepEqual(p.dark.map((c) => c.toLowerCase()), want.dark)
    assert.deepEqual(p.light.map((c) => c.toLowerCase()), want.light)
  })
}
