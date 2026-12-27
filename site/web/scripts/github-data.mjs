#!/usr/bin/env node
// Données GitHub de la page /roadmap/, prises avant la construction (les pages, elles, n'appellent jamais GitHub) :
// issues ouvertes portant le label « roadmap », versions publiées, photos des contributeurs.
//   GH_TOKEN=… node site/web/scripts/github-data.mjs   → src/data/github.json et public/avatars/ (non versionnés)
// Sans ces fichiers, la page se construit quand même : sujets de src/data/roadmap.json, initiales à la place des photos.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { people } from '../../../scripts/contributors.mjs'

const web = fileURLToPath(new URL('..', import.meta.url))
const { repository, releases } = JSON.parse(readFileSync(`${web}../../backend/releases.json`, 'utf8'))
const repo = repository.replace('https://github.com/', '')
const headers = { 'User-Agent': 'looty-site', ...(process.env.GH_TOKEN ? { Authorization: `Bearer ${process.env.GH_TOKEN}` } : {}) }
const get = async (url, h = headers) => {
  const res = await fetch(url, { headers: h })
  if (!res.ok) throw new Error(`${url}: ${res.status}`)
  return res
}
const api = async (path) => (await get(`https://api.github.com/repos/${repo}/${path}`)).json()

const issues = (await api('issues?labels=roadmap&state=open&per_page=100')).filter((i) => !i.pull_request)
  .map((i) => ({ number: i.number, title: i.title, author: i.user.type === 'User' ? i.user.login : null }))
const tags = (await api('git/matching-refs/tags/')).map((t) => t.ref.replace('refs/tags/', '')).filter((t) => /^(web|android|desktop)-v/.test(t))

rmSync(`${web}public/avatars`, { recursive: true, force: true })
mkdirSync(`${web}public/avatars`, { recursive: true })
const EXT = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp', 'image/gif': 'gif' }
const avatars = {}
for (const login of new Set([repo.split('/')[0], ...people(releases).map((p) => p.login), ...issues.map((i) => i.author).filter(Boolean)])) {
  // Un compte supprimé ou renommé n'empêche pas de publier le site : ses initiales s'affichent.
  try {
    const res = await get(`https://github.com/${login}.png?size=96`, { 'User-Agent': 'looty-site' })
    const ext = EXT[res.headers.get('content-type')?.split(';')[0]]
    if (!ext) throw new Error('unexpected type')
    writeFileSync(`${web}public/avatars/${login}.${ext}`, Buffer.from(await res.arrayBuffer()))
    avatars[login] = `/avatars/${login}.${ext}`
  } catch (e) {
    console.warn(`avatar of ${login}: ${e.message}`)
  }
}
writeFileSync(`${web}src/data/github.json`, JSON.stringify({ issues, tags, avatars }, null, 2))
console.log(`roadmap: ${issues.length} issues, ${tags.length} tags, ${Object.keys(avatars).length} avatars`)
