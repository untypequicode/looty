#!/usr/bin/env node
// Vérifie les pages construites (dist/) : chacune a un titre, une description, un canonical, ses hreflang (en, fr,
// x-default), Open Graph et Twitter Card, des données structurées valides, et figure au plan du site. Vérifie aussi
// que le générateur (/install/) ne contient aucun appel réseau (docs/adr/0005). Vérifie enfin les longueurs (titre 25 à 65
// caractères, description 70 à 170), l'unicité des titres et descriptions, les dimensions des images et les fichiers
// annexes (llms.txt, security.txt, manifeste). Sortie en erreur sinon (CI).
//   npm run build && node scripts/check-seo.mjs
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'

const dist = new URL('../dist/', import.meta.url).pathname
const origin = process.env.SITE_URL || 'https://looty.untypequicode.fr'
const errors = []
const fail = (page, msg) => errors.push(`${page}: ${msg}`)

const pages = []
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) {
      if (name !== 'pagefind' && name !== '_astro' && name !== 'shots' && name !== 'fdroid') walk(path)
    } else if (name === 'index.html') pages.push(path)
  }
}
walk(dist)

const sitemap = readFileSync(join(dist, 'sitemap.xml'), 'utf8')
const attr = (tag, name) => tag.match(new RegExp(`${name}="([^"]*)"`))?.[1]
const unescape = (s) => s.replaceAll('&amp;', '&').replaceAll('&quot;', '"').replaceAll('&#39;', "'")
const seen = { title: new Map(), description: new Map() }

for (const file of pages) {
  const page = '/' + relative(dist, file).replace(/index\.html$/, '')
  const html = readFileSync(file, 'utf8')
  const head = html.slice(html.indexOf('<head'), html.indexOf('</head>'))
  const metas = head.match(/<meta [^>]*>/g) ?? []
  const links = head.match(/<link [^>]*>/g) ?? []
  const meta = (key, value) => metas.find((m) => attr(m, key) === value)
  const title = head.match(/<title[^>]*>([^<]*)<\/title>/)?.[1]?.trim()
  if (!title) fail(page, 'no <title>')
  // Polices en fichiers seulement : la CSP du serveur (font-src 'self') bloque les polices en data:.
  if (html.includes('url(data:font')) fail(page, 'font inlined as data: (blocked by the CSP)')
  const description = attr(meta('name', 'description') ?? '', 'content')?.trim()
  if (!description) fail(page, 'no meta description')
  const len = (v) => [...unescape(v ?? '')].length
  if (title && (len(title) < 25 || len(title) > 65)) fail(page, `title is ${len(title)} characters (25–65): ${title}`)
  if (description && (len(description) < 70 || len(description) > 170)) fail(page, `description is ${len(description)} characters (70–170)`)
  for (const [key, value] of [['title', title], ['description', description]]) {
    if (!value) continue
    if (seen[key].has(value)) fail(page, `same ${key} as ${seen[key].get(value)}`)
    else seen[key].set(value, page)
  }
  if (!/max-image-preview:large/.test(attr(meta('name', 'robots') ?? '', 'content') ?? '')) fail(page, 'no robots max-image-preview:large')
  if (!attr(meta('property', 'og:image:alt') ?? '', 'content')) fail(page, 'no og:image:alt')
  // Images du contenu : largeur et hauteur, contre les décalages de mise en page (CLS).
  const body = html.slice(html.indexOf('</head>'))
  for (const img of body.match(/<img [^>]*>/g) ?? []) if (!/\swidth=/.test(img) || !/\sheight=/.test(img)) fail(page, `image without width/height: ${img.slice(0, 90)}`)
  const canonical = attr(links.find((l) => attr(l, 'rel') === 'canonical') ?? '', 'href')
  if (canonical !== `${origin}${page}`) fail(page, `canonical is ${canonical}, expected ${origin}${page}`)
  for (const lang of ['en', 'fr', 'x-default']) {
    if (!links.some((l) => attr(l, 'rel') === 'alternate' && attr(l, 'hreflang') === lang && attr(l, 'href')?.startsWith(origin))) fail(page, `no hreflang ${lang}`)
  }
  for (const [key, value] of [['property', 'og:title'], ['property', 'og:description'], ['property', 'og:image'], ['property', 'og:url'], ['name', 'twitter:card']]) {
    if (!attr(meta(key, value) ?? '', 'content')) fail(page, `no ${value}`)
  }
  const og = attr(meta('property', 'og:image') ?? '', 'content')
  if (og?.startsWith(origin) && !existsSync(join(dist, new URL(og).pathname))) fail(page, `${og} is not built`)
  if (!sitemap.includes(`<loc>${origin}${page}</loc>`)) fail(page, 'not in sitemap.xml')
  const graphs = []
  for (const m of html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)) {
    try {
      const data = JSON.parse(unescape(m[1]))
      graphs.push(...(data['@graph'] ?? [data]))
    } catch {
      fail(page, 'JSON-LD is not valid JSON')
    }
  }
  const types = graphs.map((g) => g['@type'])
  if (/^\/(fr\/)?$/.test(page)) for (const t of ['SoftwareApplication', 'Organization']) if (!types.includes(t)) fail(page, `no ${t} JSON-LD`)
  if (/^\/(fr\/)?docs\//.test(page) && !types.includes('BreadcrumbList')) fail(page, 'no BreadcrumbList JSON-LD')
  if (/^\/(fr\/)?docs\/faq\/$/.test(page) && !types.includes('FAQPage')) fail(page, 'no FAQPage JSON-LD')
  if (/^\/(fr\/)?install\/$/.test(page)) {
    if (!types.includes('BreadcrumbList')) fail(page, 'no BreadcrumbList JSON-LD')
    // Le générateur ne fait aucune requête : ni dans la page, ni dans son script.
    const scripts = [...html.matchAll(/src="(\/_astro\/[^"]+\.js)"/g)].map((m) => m[1])
    if (!scripts.length) fail(page, 'generator script not found')
    for (const s of scripts) {
      const code = readFileSync(join(dist, s), 'utf8')
      if (/\bfetch\s*\(|XMLHttpRequest|sendBeacon|new\s+WebSocket|new\s+EventSource/.test(code)) fail(page, `${s} makes network calls`)
    }
    if (/<form[^>]*\saction=/.test(html)) fail(page, 'the form has an action')
  }
}
for (const file of ['llms.txt', 'robots.txt', 'site.webmanifest', '.well-known/security.txt']) if (!existsSync(join(dist, file))) fail('/' + file, 'not built')
if (!readFileSync(join(dist, 'robots.txt'), 'utf8').includes('Sitemap:')) fail('/robots.txt', 'no Sitemap line')
for (const page of ['/', '/fr/', '/install/', '/fr/install/', '/docs/', '/fr/docs/']) if (!pages.some((p) => '/' + relative(dist, p).replace(/index\.html$/, '') === page)) fail(page, 'page not built')

if (errors.length) {
  console.error(errors.join('\n'))
  console.error(`\n${errors.length} problem(s) in ${pages.length} pages`)
  process.exit(1)
}
console.log(`SEO: ${pages.length} pages checked (title, description, canonical, hreflang, Open Graph, JSON-LD, sitemap)`)
