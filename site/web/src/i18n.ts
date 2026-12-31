export type Lang = 'en' | 'fr'
export const REPO = 'https://github.com/untypequicode/looty'
export const DEMO = 'https://demo.looty.untypequicode.fr'

const en = {
  title: 'Looty: self-hosted tasks, documents and calendar for your team',
  description: 'Free, open-source and self-hosted alternative to Notion and Trello: kanban boards, collaborative docs, CalDAV calendar, mail, offline Android apps.',
  // Liste des fonctions de la fiche logiciel (JSON-LD featureList de l'accueil).
  features: ['Kanban boards, lists, timelines and recurring tasks', 'Collaborative documents with LaTeX, diagrams and drawings', 'Presentations with presenter view, PowerPoint import and export', 'CalDAV calendar and subscription feeds', 'Mail client', 'Projects and Python or R notebooks', 'Voice calls', 'Offline Android, Linux and Windows apps', 'OpenID Connect sign-in', 'Ten themes in light and dark'],
  notFoundDescription: 'This page does not exist on the Looty website. Go back to the home page, the features or the documentation.',
  nav: { home: 'Home', features: 'Features', themes: 'Themes', roadmap: 'Roadmap', apps: 'Apps', host: 'Self-host', docs: 'Docs', download: 'Download' },
  hero: {
    cta: 'Try the demo',
    shot: 'The Looty home page: today’s events, your tasks, documents and board progress',
  },
  footer: { faq: 'FAQ', compare: 'Compare', install: 'Configuration generator', product: 'Product', project: 'Project', releases: 'All releases', source: 'Source code', license: 'Licence GPL-3.0', privacy: 'Privacy', issues: 'Report an issue', language: 'Language', tag: 'Free software, made to be hosted by you.' },
  notFound: 'Page not found', home: 'Back to the home page',
  other: { code: 'fr', label: 'FR', href: '/fr/', name: 'Français' }, homeHref: '/', theme: 'Toggle light and dark theme', menu: 'Menu', skip: 'Skip to content',
  copy: 'Copy', copied: 'Copied',
}

const fr: typeof en = {
  title: 'Looty : tâches, documents et agenda auto-hébergés en équipe',
  description: 'Alternative libre et auto-hébergée à Notion et Trello : tableaux kanban, documents collaboratifs, agenda CalDAV, mail, apps Android hors ligne.',
  features: ['Tableaux kanban, listes, chronologies et tâches récurrentes', 'Documents collaboratifs avec LaTeX, diagrammes et dessins', 'Présentations avec vue présentateur, import et export PowerPoint', 'Agenda CalDAV et abonnements', 'Client mail', 'Projets et notebooks Python ou R', 'Appels vocaux', 'Applications Android, Linux et Windows hors ligne', 'Connexion OpenID Connect', 'Dix thèmes en clair et en sombre'],
  notFoundDescription: 'Cette page n’existe pas sur le site de Looty. Revenez à l’accueil, aux fonctionnalités ou à la documentation.',
  nav: { home: 'Accueil', features: 'Fonctionnalités', themes: 'Thèmes', roadmap: 'Feuille de route', apps: 'Applications', host: 'Héberger', docs: 'Documentation', download: 'Télécharger' },
  hero: {
    cta: 'Essayer la démo',
    shot: 'L’accueil de Looty : événements du jour, vos tâches, documents et avancement des tableaux',
  },
  footer: { faq: 'FAQ', compare: 'Comparer', install: 'Générateur de configuration', product: 'Produit', project: 'Projet', releases: 'Toutes les versions', source: 'Code source', license: 'Licence GPL-3.0', privacy: 'Confidentialité', issues: 'Signaler un problème', language: 'Langue', tag: 'Logiciel libre, fait pour être hébergé par vous.' },
  notFound: 'Page introuvable', home: 'Retour à l’accueil',
  other: { code: 'en', label: 'EN', href: '/', name: 'English' }, homeHref: '/fr/', theme: 'Basculer entre thème clair et sombre', menu: 'Menu', skip: 'Aller au contenu',
  copy: 'Copier', copied: 'Copié',
}

export const t = { en, fr }
