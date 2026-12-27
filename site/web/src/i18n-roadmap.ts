// Textes de la page « Feuille de route » (/roadmap/).
import type { Lang } from './i18n'

const count = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`

const en = {
  title: 'Looty roadmap, releases and contributors',
  description: 'What is coming to Looty, every version already released for the web, Android and desktop, and the people who contributed to each one.',
  h: 'Roadmap',
  lead: 'What is coming, what is already out, and the people behind each version.',
  people: {
    h: 'The people who build Looty', p: 'Looty is free software. Everyone whose code, idea or bug report ends up in a version is named here and in its notes.', cta: 'Contribute on GitHub', maintainer: 'Maintainer',
    prs: (n: number) => count(n, 'pull request', 'pull requests'), issues: (n: number) => count(n, 'idea or report', 'ideas or reports'),
  },
  next: { h: 'Coming up', p: 'What we want to do next. There are no dates, and the list can change.', by: 'Suggested by', follow: 'Follow issue' },
  past: {
    h: 'Already released', platform: 'Platform', platforms: { all: 'All', web: 'Web', android: 'Android', desktop: 'Desktop' }, withPeople: 'With contributors',
    one: '{n} version', many: '{n} versions', contributors: 'Contributors:', thanks: 'Thanks for the idea or report:', page: 'See this version on GitHub', empty: 'No version matches these filters.',
  },
}
const fr: typeof en = {
  title: 'Feuille de route de Looty, versions et contributeurs',
  description: 'Ce qui arrive dans Looty, toutes les versions déjà sorties pour le web, Android et le bureau, et les personnes qui ont contribué à chacune.',
  h: 'Feuille de route',
  lead: 'Ce qui arrive, ce qui est déjà sorti, et les personnes derrière chaque version.',
  people: {
    h: 'Ils construisent Looty', p: 'Looty est un logiciel libre. Toute personne dont le code, l’idée ou le signalement arrive dans une version est citée ici et dans ses notes.', cta: 'Contribuer sur GitHub', maintainer: 'Mainteneur',
    prs: (n) => count(n, 'pull request', 'pull requests'), issues: (n) => count(n, 'idée ou signalement', 'idées ou signalements'),
  },
  next: { h: 'À venir', p: 'Ce que nous voulons faire ensuite. Sans date, et la liste peut changer.', by: 'Proposé par', follow: 'Suivre l’issue' },
  past: {
    h: 'Déjà sorti', platform: 'Plateforme', platforms: { all: 'Tout', web: 'Web', android: 'Android', desktop: 'Bureau' }, withPeople: 'Avec contributeurs',
    one: '{n} version', many: '{n} versions', contributors: 'Contributeurs :', thanks: 'Merci pour l’idée ou le signalement :', page: 'Voir cette version sur GitHub', empty: 'Aucune version ne correspond à ces filtres.',
  },
}
export const rm: Record<Lang, typeof en> = { en, fr }
