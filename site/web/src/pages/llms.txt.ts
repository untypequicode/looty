// /llms.txt (https://llmstxt.org) : résumé du projet et plan de la documentation pour les assistants et moteurs de
// réponse (ChatGPT, Perplexity, Claude…). Fabriqué à la construction depuis la documentation anglaise : jamais périmé.
import type { APIRoute } from 'astro'
import { getCollection } from 'astro:content'
import { t, REPO, DEMO } from '../i18n'

export const GET: APIRoute = async ({ site }) => {
  const url = (p: string) => new URL(p, site).href
  const docs = (await getCollection('docs')).filter((d) => !d.id.startsWith('fr/'))
  const path = (id: string) => `/${id.replace(/(^|\/)index$/, '').replace(/\.mdx?$/, '')}/`.replace(/\/+$/, '/')
  const section = (prefix: string, name: string) => {
    const items = docs.filter((d) => d.id.startsWith(prefix)).sort((a, b) => a.id.localeCompare(b.id))
    return `## ${name}\n\n${items.map((d) => `- [${d.data.title}](${url(path(d.id))}): ${d.data.description ?? ''}`).join('\n')}\n`
  }
  const body = `# Looty

> ${t.en.description}

Looty is free software (GPL-3.0) that a team or a school runs on its own server (Docker Compose or NixOS). It brings together kanban boards and tasks, collaborative documents (LaTeX, diagrams), presentations, a CalDAV calendar, a mail client, projects and notebooks, Moodle, voice calls, and apps for Android, Linux and Windows that work offline. The interface is in English and French. There is no hosted offer: this website distributes the apps and the documentation.

- Website: ${url('/')} (French: ${url('/fr/')})
- Features: ${url('/features/')}
- Roadmap, releases and contributors: ${url('/roadmap/')}
- Configuration generator: ${url('/install/')}
- Public demo with fictional data: ${DEMO}
- Source code: ${REPO}

${section('docs/use', 'Use Looty')}
${section('docs/host', 'Host Looty')}
${section('docs/reference', 'Reference')}
${section('docs/compare', 'Looty compared')}
## Optional

- [FAQ](${url('/docs/faq/')}): frequently asked questions
- [Privacy policy](${url('/privacy/')}): what the apps store, send and keep
- [Themes](${url('/themes/')}): the ten interface themes
`
  return new Response(body, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } })
}
