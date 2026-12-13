// Documentation (Starlight) : en-têtes que Starlight n'ajoute pas lui-même, pour le référencement et le partage.
// Il fournit déjà la description, canonical, hreflang (fr, en, x-default) et Open Graph ; on ajoute :
// - la balise <title> de référencement (`seoTitle` du frontmatter, sinon « <titre> · Looty docs »), reprise par Open Graph ;
// - l'image d'aperçu de la page et son texte, la Twitter Card, les consignes d'aperçu pour les moteurs ;
// - les données structurées (JSON-LD) : fil d'Ariane (BreadcrumbList) et article technique (TechArticle, date de mise à jour).
import { defineRouteMiddleware } from '@astrojs/starlight/route-data'
import { execFileSync } from 'node:child_process'

// Date du dernier commit du fichier (git présent en développement et en CI), sinon rien : jamais une date inventée.
const modified = new Map<string, string | undefined>()
const lastCommit = (file: string | undefined) => {
  if (!file) return undefined
  if (!modified.has(file)) {
    let date: string | undefined
    try {
      date = execFileSync('git', ['log', '-1', '--format=%cI', '--', file], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim() || undefined
    } catch {
      date = undefined
    }
    modified.set(file, date)
  }
  return modified.get(file)
}

export const onRequest = defineRouteMiddleware((context) => {
  const route = context.locals.starlightRoute
  const site = context.site ?? new URL('https://looty.untypequicode.fr')
  const abs = (path: string) => new URL(path, site).href
  const fr = route.lang === 'fr'
  const data = route.entry.data as typeof route.entry.data & { seoTitle?: string }
  const title = data.title
  const pageTitle = data.seoTitle ?? `${title} · ${fr ? 'Documentation Looty' : 'Looty docs'}`
  const description = data.description ?? ''
  const image = abs(`/og/${route.entry.id}.png`)
  const imageAlt = `${title} — ${fr ? 'documentation de Looty' : 'Looty documentation'}`
  const docsHome = fr ? '/fr/docs/' : '/docs/'
  const here = context.url.pathname
  const url = abs(here)

  // Titre : celui de Starlight (« titre | Looty ») est remplacé, ainsi que og:title.
  for (const tag of route.head) {
    if (tag.tag === 'title') tag.content = pageTitle
    if (tag.tag === 'meta' && tag.attrs?.property === 'og:title') tag.attrs.content = pageTitle
  }

  const crumbs: [string, string][] = [[fr ? 'Accueil' : 'Home', fr ? '/fr/' : '/'], ['Documentation', docsHome]]
  if (here !== docsHome) crumbs.push([title, here])
  const dateModified = lastCommit(route.entry.filePath)
  const ld = {
    '@context': 'https://schema.org',
    '@graph': [
      {
        '@type': 'TechArticle',
        '@id': `${url}#article`,
        headline: title,
        name: pageTitle,
        description,
        url,
        inLanguage: route.lang,
        image,
        ...(dateModified ? { dateModified } : {}),
        isPartOf: { '@id': abs('/#website') },
        about: { '@id': abs('/#software') },
        author: { '@id': abs('/#organization') },
        publisher: { '@id': abs('/#organization') },
        mainEntityOfPage: url,
        breadcrumb: { '@id': `${url}#breadcrumb` },
      },
      {
        '@type': 'BreadcrumbList',
        '@id': `${url}#breadcrumb`,
        itemListElement: crumbs.map(([name, path], i) => ({ '@type': 'ListItem', position: i + 1, name, item: abs(path) })),
      },
    ],
  }
  route.head.push(
    { tag: 'meta', attrs: { name: 'robots', content: 'index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1' } },
    { tag: 'meta', attrs: { property: 'og:image', content: image } },
    { tag: 'meta', attrs: { property: 'og:image:type', content: 'image/png' } },
    { tag: 'meta', attrs: { property: 'og:image:width', content: '1200' } },
    { tag: 'meta', attrs: { property: 'og:image:height', content: '630' } },
    { tag: 'meta', attrs: { property: 'og:image:alt', content: imageAlt } },
    { tag: 'meta', attrs: { name: 'twitter:title', content: pageTitle } },
    { tag: 'meta', attrs: { name: 'twitter:description', content: description } },
    { tag: 'meta', attrs: { name: 'twitter:image', content: image } },
    { tag: 'meta', attrs: { name: 'twitter:image:alt', content: imageAlt } },
    ...(dateModified ? [{ tag: 'meta' as const, attrs: { property: 'article:modified_time', content: dateModified } }] : []),
    { tag: 'link', attrs: { rel: 'manifest', href: '/site.webmanifest' } },
    { tag: 'link', attrs: { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' } },
    { tag: 'script', attrs: { type: 'application/ld+json' }, content: JSON.stringify(ld) },
  )
})
