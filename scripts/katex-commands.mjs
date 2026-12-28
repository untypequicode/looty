#!/usr/bin/env node
// Commandes et environnements que KaTeX accepte, pour que le serveur signale à un client MCP une formule qui
// s'afficherait en erreur (backend/src/ai_pages/math_check.rs) : KaTeX, lui, ne tourne que dans le navigateur.
//   node scripts/katex-commands.mjs --write | --check     (après `npm ci` dans frontend/)
import { readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'

const root = new URL('../', import.meta.url).pathname
const require = createRequire(root + 'frontend/package.json')
const katex = require('katex')
const { scopeBuilder } = await import(root + 'frontend/app/editor/latex.ts')
const FILE = root + 'backend/src/ai_pages/katex_commands.txt'
const source = readFileSync(require.resolve('katex/dist/katex.js'), 'utf8')

// Tout ce qui ressemble à une commande dans KaTeX, gardé seulement si KaTeX ne la dit pas inconnue.
const unknown = (tex, what) => { try { katex.renderToString(tex, { throwOnError: true, strict: false, trust: false }); return false } catch (e) { return e.message.includes(what) } }
const names = new Set([...source.matchAll(/\\\\([a-zA-Z@]+)/g)].map((m) => m[1]))
const commands = [...names].filter((n) => !n.includes('@') && !unknown(`\\${n}`, 'Undefined control sequence')).sort()
const words = new Set([...source.matchAll(/["']([a-zA-Z]{2,20}\*?)["']/g)].map((m) => m[1]))
const environments = [...words].filter((n) => !unknown(`\\begin{${n}}\\end{${n}}`, 'No such environment')).sort()
// Paquets que Looty imite après un \usepackage (editor/latex.ts) ; \ce et \pu viennent de l'extension mhchem.
const packages = ['physics', 'siunitx', 'dsfont', 'bbm', 'gensymb'].map((p) => [p, Object.keys(scopeBuilder().next(`\\usepackage{${p}}`).macros).map((m) => m.slice(1)).sort()])
packages.push(['mhchem', ['ce', 'pu']])
const text = `# Généré par scripts/katex-commands.mjs (KaTeX ${katex.version}) : ne pas modifier à la main.\n${commands.join('\n')}\n# environnements\n${environments.join('\n')}\n${packages.map(([p, m]) => `# paquet ${p}\n${m.join('\n')}\n`).join('')}`

if (process.argv[2] === '--write') { writeFileSync(FILE, text); console.log(`${commands.length} commandes, ${environments.length} environnements`) }
else if (process.argv[2] === '--check') {
  if (readFileSync(FILE, 'utf8') !== text) { console.error('katex_commands.txt is out of date: run node scripts/katex-commands.mjs --write'); process.exit(1) }
  console.log('KaTeX commands up to date')
} else { console.error('Usage: node scripts/katex-commands.mjs --write | --check'); process.exit(1) }
