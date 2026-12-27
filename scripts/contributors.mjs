#!/usr/bin/env node
// Contributeurs de chaque version (champs « contributors » et « thanks » de backend/releases.json), calculés depuis GitHub.
//   node scripts/contributors.mjs --write      crédite les pull requests pas encore citées dans la version en préparation
//   node scripts/contributors.mjs --check      échoue s'il en manque (CI des pull requests)
//   node scripts/contributors.mjs --backfill   crédite aussi les versions déjà publiées, d'après leurs tags
// Jeton facultatif : GH_TOKEN. Il faut l'historique complet du dépôt (et ses tags pour --backfill).
//
// Une pull request est créditée une fois par plateforme dont elle modifie les fichiers : android/ (et fastlane/), desktop/,
// tout le reste compte pour le web. « thanks » : auteurs des issues qu'elles ferment ; on peut en ajouter à la main,
// rien n'est jamais retiré. Le mainteneur, les robots et les assistants ne sont pas cités.
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const FILE = `${root}backend/releases.json`
const NOT_PEOPLE = new Set(['claude', 'copilot', 'copilot-swe-agent', 'web-flow', 'ghost'])
const START = '<!-- contributors:start (scripts/contributors.mjs) -->', END = '<!-- contributors:end -->'

/** Plateformes créditées pour ces fichiers. */
export function platformsOf(paths) {
  const of = (p) => (/^(android|fastlane)\//.test(p) ? 'android' : p.startsWith('desktop/') ? 'desktop' : p.startsWith('graphify-out/') ? null : 'web')
  return [...new Set(paths.map(of).filter(Boolean))]
}

export const isPerson = (author, maintainer) =>
  !!author?.login && author.__typename === 'User' && author.login.toLowerCase() !== maintainer.toLowerCase() && !NOT_PEOPLE.has(author.login.toLowerCase())

/** Ajoute `n` à la personne `login` dans `list` ; faux s'il y était déjà. */
function credit(release, field, key, login, n) {
  const list = (release[field] ??= [])
  let who = list.find((c) => c.login.toLowerCase() === login.toLowerCase())
  if (!who) list.push((who = { login, [key]: [] }))
  if (who[key].includes(n)) return false
  who[key] = [...who[key], n].sort((a, b) => a - b)
  return true
}

/**
 * Crédite `prs` dans `releases` ; `target(pr, platform)` donne la version, ou rien.
 * Ce qui est déjà cité dans une version de la plateforme ne l'est pas une deuxième fois. Renvoie les ajouts.
 */
export function creditAll(releases, prs, maintainer, target) {
  const added = []
  for (const pr of prs) for (const platform of platformsOf(pr.files)) {
    const release = target(pr, platform)
    if (!release) continue
    const cited = (field, key, n) => releases.some((r) => r.platform === platform && r[field]?.some((c) => c[key].includes(n)))
    const add = (field, key, login, n) => {
      if (!cited(field, key, n) && credit(release, field, key, login, n)) added.push(`${platform} ${release.version}: @${login} #${n}`)
    }
    if (isPerson(pr.author, maintainer)) add('contributors', 'prs', pr.author.login, pr.number)
    for (const issue of pr.issues) if (isPerson(issue.author, maintainer)) add('thanks', 'issues', issue.author.login, issue.number)
  }
  return added
}

/** Personnes citées, toutes versions confondues : pull requests et issues comptées une seule fois. */
export function people(releases) {
  const all = new Map()
  for (const r of releases) for (const [field, key] of [['contributors', 'prs'], ['thanks', 'issues']]) for (const c of r[field] ?? []) {
    const p = all.get(c.login) ?? { login: c.login, prs: new Set(), issues: new Set() }
    c[key].forEach((n) => p[key].add(n))
    all.set(c.login, p)
  }
  return [...all.values()].map((p) => ({ login: p.login, prs: [...p.prs], issues: [...p.issues] })).sort((a, b) => b.prs.length - a.prs.length || b.issues.length - a.issues.length || a.login.localeCompare(b.login))
}

/** Section Markdown d'une version (page de release GitHub) ; vide sans contribution extérieure. */
export function credits(release, lang) {
  const w = lang === 'fr' ? { title: 'Contributeurs', thanks: 'Merci pour l’idée ou le signalement', colon: ' : ' } : { title: 'Contributors', thanks: 'Thanks for the idea or report', colon: ': ' }
  const line = (c, key) => `@${c.login} (${c[key].map((n) => `#${n}`).join(', ')})`
  const lines = (release.contributors ?? []).map((c) => `- ${line(c, 'prs')}`)
  if (release.thanks?.length) lines.push(`- ${w.thanks}${w.colon}${release.thanks.map((c) => line(c, 'issues')).join(', ')}`)
  return lines.length ? [`### ${w.title}`, '', ...lines, ''] : []
}

/** Le fichier garde sa mise en forme : seules les lignes des deux champs sont réécrites, à la fin de leur version. */
export function render(text, releases) {
  const value = (list) => `[${list.map((c) => `{ ${Object.entries(c).map(([k, v]) => `"${k}": ${Array.isArray(v) ? `[${v.join(', ')}]` : JSON.stringify(v)}`).join(', ')} }`).join(', ')}]`
  const out = []
  let i = 0
  for (const line of text.split('\n')) {
    if (/^ {6}"(contributors|thanks)": /.test(line)) continue
    if (/^ {4}\},?$/.test(line)) {
      const r = releases[i++]
      const fields = ['contributors', 'thanks'].filter((f) => r[f]?.length).map((f) => `      "${f}": ${value(r[f])}`)
      out.push([out.pop().replace(/,$/, ''), ...fields].join(',\n'))
    }
    out.push(line)
  }
  if (i !== releases.length) throw new Error('releases.json: unexpected layout')
  return out.join('\n')
}

async function gql(query, variables) {
  const token = process.env.GH_TOKEN || process.env.GITHUB_TOKEN || execFileSync('gh', ['auth', 'token'], { encoding: 'utf8' }).trim()
  const res = await fetch('https://api.github.com/graphql', { method: 'POST', headers: { Authorization: `Bearer ${token}`, 'User-Agent': 'looty-contributors' }, body: JSON.stringify({ query, variables }) })
  const body = await res.json()
  if (!res.ok || body.errors) throw new Error(`GitHub: ${res.status} ${JSON.stringify(body.errors ?? body)}`)
  return body.data
}

/** Pull requests fusionnées dans main, de la plus ancienne à la plus récente. */
async function mergedPrs(owner, name) {
  const out = []
  for (let after = null; ;) {
    const { repository } = await gql(`query($owner:String!,$name:String!,$after:String){repository(owner:$owner,name:$name){pullRequests(states:MERGED,baseRefName:"main",first:50,after:$after,orderBy:{field:CREATED_AT,direction:ASC}){
      pageInfo{hasNextPage endCursor} nodes{number author{login __typename} mergeCommit{oid} files(first:100){nodes{path}} closingIssuesReferences(first:20){nodes{number author{login __typename}}}}}}}`, { owner, name, after })
    const { nodes, pageInfo } = repository.pullRequests
    for (const n of nodes) out.push({ number: n.number, author: n.author, commit: n.mergeCommit?.oid, files: (n.files?.nodes ?? []).map((f) => f.path), issues: n.closingIssuesReferences.nodes })
    if (!pageInfo.hasNextPage) return out
    after = pageInfo.endCursor
  }
}

const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()
const contains = (ref, commit) => { try { git('merge-base', '--is-ancestor', commit, ref); return true } catch { return false } }
const semver = (v) => v.split('.').map(Number)
const older = (a, b) => { const [x, y] = [semver(a.version), semver(b.version)]; return x[0] - y[0] || x[1] - y[1] || x[2] - y[2] }

function readme(releases) {
  const path = `${root}README.md`, text = readFileSync(path, 'utf8')
  const [a, b] = [text.indexOf(START), text.indexOf(END)]
  if (a < 0 || b < 0) throw new Error('README.md: contributors markers not found')
  const plural = (n, w) => `${n} ${w}${n > 1 ? 's' : ''}`
  const rows = people(releases).map((p) => `- [@${p.login}](https://github.com/${p.login}): ${[p.prs.length && plural(p.prs.length, 'pull request'), p.issues.length && plural(p.issues.length, 'idea or report').replace('idea or reports', 'ideas or reports')].filter(Boolean).join(', ')}`)
  return { path, text, next: `${text.slice(0, a)}${START}\n${rows.join('\n')}\n${text.slice(b)}` }
}

async function main(mode) {
  const text = readFileSync(FILE, 'utf8')
  const { repository, releases } = JSON.parse(text)
  const [owner, name] = repository.replace('https://github.com/', '').split('/')
  const tags = new Set(git('ls-remote', '--tags', repository).split('\n').map((l) => l.split('refs/tags/')[1]))
  const published = (r) => tags.has(`${r.platform}-v${r.version}`)
  const byPlatform = Object.fromEntries(['web', 'android', 'desktop'].map((p) => [p, releases.filter((r) => r.platform === p).sort(older)]))
  const prs = (await mergedPrs(owner, name)).filter((p) => p.commit && contains('HEAD', p.commit))
  const next = (platform) => { const r = byPlatform[platform].at(-1); return r && !published(r) ? r : undefined }
  const target = mode === '--backfill'
    ? (pr, platform) => byPlatform[platform].find((r) => published(r) && contains(`${platform}-v${r.version}`, pr.commit)) ?? next(platform)
    : (_, platform) => next(platform)
  const added = creditAll(releases, prs, owner, target)
  const doc = readme(releases)
  if (mode === '--check') {
    if (added.length || doc.next !== doc.text) {
      console.error(`Contributors missing from backend/releases.json or README.md:\n${added.map((a) => `  ${a}`).join('\n')}\nRun: node scripts/contributors.mjs --write`)
      process.exit(1)
    }
    console.log('contributors ok')
    return
  }
  writeFileSync(FILE, render(text, releases))
  writeFileSync(doc.path, doc.next)
  console.log(added.join('\n') || 'nothing to add')
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const mode = process.argv[2]
  if (!['--write', '--check', '--backfill'].includes(mode)) { console.error('Usage: contributors.mjs --write | --check | --backfill'); process.exit(2) }
  await main(mode)
}
