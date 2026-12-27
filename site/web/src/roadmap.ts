// Page /roadmap/ : à venir (src/data/roadmap.json et issues « roadmap »), versions et contributeurs (backend/releases.json).
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import planned from './data/roadmap.json'
import type { Lang } from './i18n'

type Text = Record<Lang, string>
export interface Release {
  platform: 'web' | 'android' | 'desktop'; version: string; date: string; title: Text; notes: Record<Lang, string[]>
  contributors?: { login: string; prs: number[] }[]; thanks?: { login: string; issues: number[] }[]
}
interface Github { issues: { number: number; title: string; author: string | null }[]; tags: string[]; avatars: Record<string, string> }

// Le site se construit depuis site/web (dans Docker : /w/site/web, avec /w/backend/releases.json copié).
const json = <T>(path: string) => JSON.parse(readFileSync(resolve(process.cwd(), path), 'utf8')) as T
const file = json<{ repository: string; releases: Release[] }>('../../backend/releases.json')
const github: Github | null = existsSync(resolve(process.cwd(), 'src/data/github.json')) ? json<Github>('src/data/github.json') : null

export const MAINTAINER = file.repository.split('/').at(-2)!
export const avatar = (login: string) => github?.avatars[login]
export const releaseUrl = (r: Release) => (github?.tags.includes(`${r.platform}-v${r.version}`) ? `${file.repository}/releases/tag/${r.platform}-v${r.version}` : null)
export const itemUrl = (kind: 'pull' | 'issues', n: number) => `${file.repository}/${kind}/${n}`

/** Personnes citées dans les versions, pull requests et issues comptées une seule fois. */
export const people = (() => {
  const all = new Map<string, { prs: Set<number>; issues: Set<number> }>()
  const of = (login: string) => all.get(login) ?? (all.set(login, { prs: new Set(), issues: new Set() }), all.get(login)!)
  for (const r of file.releases) {
    r.contributors?.forEach((c) => c.prs.forEach((n) => of(c.login).prs.add(n)))
    r.thanks?.forEach((c) => c.issues.forEach((n) => of(c.login).issues.add(n)))
  }
  return [...all].map(([login, c]) => ({ login, prs: c.prs.size, issues: c.issues.size })).sort((a, b) => b.prs - a.prs || b.issues - a.issues || a.login.localeCompare(b.login))
})()

/** À venir : les sujets rédigés dont une issue est encore ouverte et étiquetée, puis les autres issues étiquetées. */
export const upcoming = (lang: Lang) => {
  const open = new Map(github?.issues.map((i) => [i.number, i]))
  const written = planned.filter((p) => !github || p.issues.some((n) => open.has(n))).map((p) => {
    const issues = p.issues.filter((n) => !github || open.has(n))
    return { title: p.title[lang], text: p.text[lang] as string | null, issues, by: issues.map((n) => open.get(n)?.author) }
  })
  const known = new Set(planned.flatMap((p) => p.issues))
  const others = [...open.values()].filter((i) => !known.has(i.number)).map((i) => ({ title: i.title, text: null as string | null, issues: [i.number], by: [i.author] }))
  return [...written, ...others].map((p) => ({ ...p, by: [...new Set(p.by.filter((l): l is string => !!l && l !== MAINTAINER))] }))
}

const semver = (v: string) => v.split('.').map(Number)
/** Versions par mois, les plus récentes d'abord. */
export const months = (() => {
  const sorted = [...file.releases].sort((a, b) => {
    const [x, y] = [semver(a.version), semver(b.version)]
    return b.date.localeCompare(a.date) || a.platform.localeCompare(b.platform) * -1 || y[0]! - x[0]! || y[1]! - x[1]! || y[2]! - x[2]!
  })
  const map = new Map<string, Release[]>()
  for (const r of sorted) map.set(r.date.slice(0, 7), [...(map.get(r.date.slice(0, 7)) ?? []), r])
  return [...map].map(([month, releases]) => ({ month, releases }))
})()

/** Notes : texte échappé, **gras** et `code` seulement (comme dans l'application). */
export const noteHtml = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/`([^`]+)`/g, '<code>$1</code>')
