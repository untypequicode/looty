#!/usr/bin/env node
// Guard against hardcoded UI colours (redesign #402). Fails when a .vue, .ts or .css file under frontend/app contains a
// hex, rgb(, rgba(, hsl( or hsla( literal, `var(--x, #fff)` fallbacks included. Components use theme tokens
// (var(--bg), var(--text), var(--accent)…). Comments are ignored.
//   node scripts/check-colors.mjs
// Excluded: assets/css/themes/ (and every subfolder), tokens.css, themes.css, overrides.css, loading.css, plus the
// allow-list in scripts/check-colors.allow.json ({ file, match?, reason }; `match` is a regex tested on the line).
import { readFileSync, readdirSync } from 'node:fs'
import { join, relative } from 'node:path'

const root = new URL('../', import.meta.url).pathname
const app = join(root, 'frontend/app')
const allow = JSON.parse(readFileSync(new URL('./check-colors.allow.json', import.meta.url), 'utf8'))
for (const a of allow) if (!a.reason) { console.error(`allow-list entry without a reason: ${a.file}`); process.exit(1) }

const skipFile = /^frontend\/app\/assets\/css\/(tokens|themes|overrides|loading)\.css$/
const skipDir = /^frontend\/app\/assets\/css\/themes\//
const literal = /(?<![\w&#-])#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})(?![\w-])|\b(?:rgba?|hsla?)\(/

const files = []
const walk = (d) => {
  for (const e of readdirSync(d, { withFileTypes: true })) {
    const p = join(d, e.name)
    if (e.isDirectory()) { if (e.name !== 'node_modules' && e.name !== '.nuxt') walk(p) } else if (/\.(vue|ts|css)$/.test(e.name)) files.push(p)
  }
}
walk(app)

// Blank out comments, keeping line numbers.
const stripComments = (src, css) => {
  const blank = (m) => m.replace(/[^\n]/g, ' ')
  let out = src.replace(/\/\*[\s\S]*?\*\//g, blank).replace(/<!--[\s\S]*?-->/g, blank)
  if (!css) out = out.replace(/(^|[^:\w'"`\\])\/\/.*$/gm, blank)
  return out
}

const errors = []
let allowed = 0
for (const f of files) {
  const rel = relative(root, f)
  if (skipFile.test(rel) || skipDir.test(rel)) continue
  const rules = allow.filter((a) => a.file === rel)
  const src = readFileSync(f, 'utf8')
  const lines = stripComments(src, f.endsWith('.css')).split('\n')
  const raw = src.split('\n')
  lines.forEach((line, i) => {
    if (!literal.test(line)) return
    if (rules.some((r) => !r.match || new RegExp(r.match).test(raw[i]))) { allowed++; return }
    errors.push(`${rel}:${i + 1}: ${raw[i].trim().slice(0, 140)}`)
  })
}

if (errors.length) {
  console.error(`${errors.length} hardcoded colour(s) in frontend/app. Use a theme token (var(--bg), var(--text), var(--accent)…)`)
  console.error('or, for a legitimate case (user palette, export, fixed-dark stage…), add it with a reason to scripts/check-colors.allow.json:')
  for (const e of errors) console.error('  ' + e)
  process.exit(1)
}
console.log(`Colours OK: no hardcoded colour literal in ${files.length} files (${allowed} allow-listed lines).`)
