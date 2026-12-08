export type Lang = 'en' | 'fr'
export const REPO = 'https://github.com/untypequicode/looty'
export const DEMO = 'https://demo.looty.untypequicode.fr'

const en = {
  title: 'Looty: self-hosted tasks, documents and calendar for your team',
  description: 'Looty is a free, open source and self-hosted task manager and workspace: kanban boards, collaborative documents, a CalDAV calendar, your mailbox and projects. An alternative to Notion and Trello, with Android, Linux and Windows apps that work offline.',
  nav: { home: 'Home', features: 'Features', themes: 'Themes', apps: 'Apps', host: 'Self-host', docs: 'Docs', download: 'Download' },
  hero: {
    cta: 'Try the demo',
    shot: 'The Looty home page: today’s events, your tasks, documents and board progress',
  },
  footer: { faq: 'FAQ', compare: 'Compare', install: 'Configuration generator', product: 'Product', project: 'Project', releases: 'All releases', source: 'Source code', license: 'Licence GPL-3.0', issues: 'Report an issue', language: 'Language', tag: 'Free software, made to be hosted by you.' },
  notFound: 'Page not found', home: 'Back to the home page',
  other: { code: 'fr', label: 'FR', href: '/fr/', name: 'Français' }, homeHref: '/', theme: 'Toggle light and dark theme', menu: 'Menu', skip: 'Skip to content',
  copy: 'Copy', copied: 'Copied',
}

const fr: typeof en = {
  title: 'Looty : tâches, documents et agenda auto-hébergés pour votre équipe',
  description: 'Looty est un gestionnaire de tâches et un espace de travail libre, open source et auto-hébergé : tableaux kanban, documents collaboratifs, agenda CalDAV, boîte mail et projets. Une alternative à Notion et Trello, avec des applications Android, Linux et Windows qui fonctionnent hors ligne.',
  nav: { home: 'Accueil', features: 'Fonctionnalités', themes: 'Thèmes', apps: 'Applications', host: 'Héberger', docs: 'Documentation', download: 'Télécharger' },
  hero: {
    cta: 'Essayer la démo',
    shot: 'L’accueil de Looty : événements du jour, vos tâches, documents et avancement des tableaux',
  },
  footer: { faq: 'FAQ', compare: 'Comparer', install: 'Générateur de configuration', product: 'Produit', project: 'Projet', releases: 'Toutes les versions', source: 'Code source', license: 'Licence GPL-3.0', issues: 'Signaler un problème', language: 'Langue', tag: 'Logiciel libre, fait pour être hébergé par vous.' },
  notFound: 'Page introuvable', home: 'Retour à l’accueil',
  other: { code: 'en', label: 'EN', href: '/', name: 'English' }, homeHref: '/fr/', theme: 'Basculer entre thème clair et sombre', menu: 'Menu', skip: 'Aller au contenu',
  copy: 'Copier', copied: 'Copié',
}

export const t = { en, fr }
