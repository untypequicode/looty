// Image d'aperçu (1200×630) de chaque page de documentation, fabriquée à la construction du site (satori + resvg,
// aucun navigateur) : marque, titre et début de la description, dans la langue de la page. /og/<identifiant>.png
import type { APIRoute, GetStaticPaths } from 'astro'
import { getCollection } from 'astro:content'
import satori from 'satori'
import { Resvg } from '@resvg/resvg-js'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const font = (w: number) => readFileSync(require.resolve(`@fontsource/inter/files/inter-latin-${w}-normal.woff`))
const fonts = [{ name: 'Inter', data: font(500), weight: 500 as const }, { name: 'Inter', data: font(700), weight: 700 as const }]

// Marque fixe de Looty (la même que le favicon et l'icône du bureau, jamais recolorée par un thème), injectée en image.
const mark = `data:image/svg+xml;base64,${readFileSync(join(process.cwd(), 'public/favicon.svg')).toString('base64')}`
// Vraie capture de l'app (Nocturne, sombre), dans la langue de la page : src/og/app-<langue>.png (refaite avec site/tools/og.mjs).
const app = (lang: string) => `data:image/png;base64,${readFileSync(join(process.cwd(), `src/og/app-${lang}.png`)).toString('base64')}`
const shots = { en: app('en'), fr: app('fr') }
// Jetons de Nocturne (sombre), voir DESIGN.md.
const C = { bg: '#0c0d10', text: '#edeef2', text2: '#a3a6b3', accent: '#a3a7ff', line: 'rgba(255,255,255,0.12)' }

const el = (type: string, style: Record<string, unknown>, children?: unknown) => ({ type, props: { style: { display: 'flex', ...style }, children } })
const clip = (s: string, n: number) => (s.length > n ? s.slice(0, n - 1).replace(/\s+\S*$/, '') + '…' : s)

export const getStaticPaths: GetStaticPaths = async () => {
  const entries = await getCollection('docs')
  return entries.map((e) => ({ params: { slug: e.id }, props: { title: e.data.title, description: e.data.description ?? '', fr: e.id.startsWith('fr/') } }))
}

export const GET: APIRoute = async ({ props }) => {
  const { title, description, fr } = props as { title: string; description: string; fr: boolean }
  const long = title.length > 40
  const tree = el('div', { width: 1200, height: 630, overflow: 'hidden', background: C.bg, color: C.text, fontFamily: 'Inter' }, [
    el('div', { width: 660, flexShrink: 0, flexDirection: 'column', justifyContent: 'space-between', padding: '64px 0 60px 72px' }, [
      el('div', { alignItems: 'center', gap: 16, fontSize: 34, fontWeight: 700, letterSpacing: -0.6 }, [
        { type: 'img', props: { src: mark, width: 56, height: 56 } },
        'Looty',
        el('div', { color: C.text2, fontWeight: 500, fontSize: 28, marginLeft: 8 }, 'Documentation'),
      ]),
      el('div', { flexDirection: 'column', gap: 22, width: 540 }, [
        el('div', { fontSize: long ? 50 : 62, fontWeight: 700, lineHeight: 1.08, letterSpacing: -1.8 }, clip(title, 70)),
        el('div', { fontSize: 25, fontWeight: 500, color: C.text2, lineHeight: 1.4 }, clip(description, long ? 80 : 120)),
      ]),
      el('div', { fontSize: 24, fontWeight: 500, color: C.accent }, 'looty.untypequicode.fr'),
    ]),
    // Capture réelle de l'app, qui sort du cadre à droite.
    el('div', { marginTop: 136, width: 620, height: 356, flexShrink: 0, borderRadius: '14px 0 0 14px', border: `1px solid ${C.line}`, overflow: 'hidden' }, [
      { type: 'img', props: { src: fr ? shots.fr : shots.en, width: 620, height: 356 } },
    ]),
  ])
  const svg = await satori(tree as never, { width: 1200, height: 630, fonts })
  const png = new Resvg(svg).render().asPng()
  return new Response(png, { headers: { 'Content-Type': 'image/png' } })
}
