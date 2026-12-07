// Textes des pages ajoutées par la refonte : sélecteur de thème, accueil enrichi, fonctionnalités, thèmes.
// Tout vient du README et de la documentation du dépôt : aucun client, chiffre ni témoignage inventé.
import type { Lang } from './i18n'

const en = {
  menu: {
    button: 'Theme', label: 'Appearance of this site', themes: 'Theme', mode: 'Mode', system: 'System', light: 'Light', dark: 'Dark',
    note: 'Saved in this browser only.',
  },
  who: {
    kicker: 'Who it is for', h: 'For one person, a team or a whole organisation',
    cards: [
      ['users', 'Teams', 'Shared boards, documents written together, fine-grained roles, guests and single sign-on with your directory.'],
      ['check', 'On your own', 'Your tasks, notes and calendar on the computer and the phone, even without a network.'],
      ['school', 'Studies and teaching', 'Moodle deadlines beside your tasks, LaTeX documents and Python or R notebooks in the browser.'],
    ] as [string, string, string][],
  },
  teaser: {
    kicker: 'Themes', h: 'Ten themes, one Looty', p: 'Each workspace can pick its theme and each person can pick their own. All of them come in light and dark. This site wears them too: try one from the Theme menu.',
    cta: 'Browse the themes',
  },
  featuresCta: 'All the features',
  devices: { cta: 'See offline and devices' },
  features: {
    title: 'Looty features: boards, documents, calendar, mail and projects', description: 'Everything Looty does, area by area: kanban boards and tasks, collaborative documents, a CalDAV calendar, mail, projects, roles and guests, and offline apps for Android, Linux and Windows.',
    kicker: 'Features', h: 'Everything Looty does, area by area', sub: 'From tasks to mail, through documents, the calendar and notebooks: each part of the app, as you will see it.',
    chapters: ['Boards', 'My tasks', 'Documents', 'Calendar', 'Mail', 'Projects', 'Teams', 'Offline'],
    ids: ['boards', 'my-tasks', 'documents', 'calendar', 'mail', 'projects', 'teams', 'offline'],
    jump: 'Jump to a section',
    boards: { h: 'Boards and tasks', p: 'Each project has its board, as kanban, list, timeline or calendar. Tasks carry assignees, labels, priorities, due dates and sub-tasks.', ticks: ['Validation person by person', 'Drag and drop, keyboard shortcuts and a command palette', 'Everything with a date shows up in your calendar'], alt: 'A kanban board with four columns', url: 'looty.example.org/w/acme/board/launch' },
    mine: { h: 'My tasks, across workspaces', p: 'One place for everything that waits for you, whichever workspace it comes from, with Moodle deadlines if you follow courses.', ticks: ['Your home page gathers today’s events, your tasks and documents', 'An Android widget for the day', 'Notifications, on every app'], alt: 'The Looty home page with today’s events and tasks', url: 'looty.example.org/w/acme' },
    docs: { h: 'Collaborative documents', p: 'Write together, live, with everyone’s cursor. Formulas, diagrams, tables, code and embeds live in the same page.', ticks: ['Share by link, or with exactly the people you choose', 'Guests can be mentioned and given limited access', 'Edit offline in the apps; changes merge when you reconnect'], alt: 'A launch plan document with a callout and a diagram', url: 'looty.example.org/w/acme/doc/launch-plan' },
    calendar: { h: 'Calendar and CalDAV', p: 'Your events, your team’s and task deadlines in one place. A calendar per board, subscriptions to your other calendars and a CalDAV server for your other apps.', ticks: ['Events and recurrence', 'CalDAV subscriptions and a CalDAV server', 'Task due dates appear on it'], alt: 'Week view of the calendar with recurring events', url: 'looty.example.org/w/acme/calendar' },
    mail: { h: 'Mail alongside your work', p: 'Read your mailbox next to your tasks, documents and calendar, and turn a message into a task.', ticks: ['Connect your own mailbox with your provider’s details', 'Passwords are stored encrypted on your instance', 'Notification emails are up to the administrator'] },
    projects: { h: 'Projects: websites, LaTeX and notebooks', p: 'Small websites, LaTeX documents and Jupyter notebooks that run Python or R in the browser, or on your own PC.', ticks: ['Python and R in the browser, with nothing to install', 'Connect a Jupyter server, or your own PC', 'LaTeX formulas in documents'] },
    teams: {
      h: 'Teams, access and security', p: 'Keep control of who sees what, without making life hard for the people who work.',
      cards: [['Roles', 'Fine-grained roles, and read-only members, per workspace.'], ['Guests', 'People outside your team see only what you share with them.'], ['Single sign-on', 'OpenID Connect providers, so your directory keeps the keys.'], ['Activity', 'An activity feed and notifications keep everyone informed.']] as [string, string][],
    },
    offline: {
      h: 'Offline, on every device', p: 'The apps keep your data on the device, let you edit without a connection and sync when you are back. This site distributes them; they connect to your own Looty server.',
      cards: [
        ['phone', 'Android 8 or later', 'Native Kotlin app without Google services: notifications through UnifiedPush, a home-screen widget, sharing to Looty, offline editing and updates inside the app.'],
        ['monitor', 'Linux', 'A light desktop app with a tray icon, notifications, global shortcuts and offline mode. Debian and Ubuntu update through apt; Nix is supported too.'],
        ['monitor', 'Windows 10 and 11', 'The same desktop app, installed for your user only.'],
        ['globe', 'iPhone and iPad', 'No App Store app: open your instance in Safari and add it to the home screen. It opens full screen and can send notifications.'],
      ] as [string, string, string][],
      alt: 'The Looty Android app',
    },
    download: 'Get the apps', host: 'Host Looty', demo: 'Try the demo',
  },
  themes: {
    title: 'Looty themes: ten looks, in light and dark', description: 'Ten Looty themes, each in light and dark: Nocturne, Sumi, Grid, Metro, Cocoon, Riso, Highlighter, Departures, Stamp and Graphite. Browse them and try them on this site.',
    kicker: 'Themes', h: 'Ten themes, one Looty', sub: 'Every theme is available on every instance. The administrator picks the workspace’s, each person can pick their own, in light or dark. Open one to see it full size: the page then wears it.',
    view: 'See the theme', all: 'All themes', previewLabel: 'Preview of the app in the {name} theme', theme: 'Theme',
    use: 'Use this theme on the site', used: 'This theme is used on the site', fonts: 'Fonts', palette: 'Palette', modes: 'Light and dark',
    signature: 'The theme’s signature', motion: 'Motion', signatureMore: 'The rest does not move: same screens, same shortcuts, same controls. Only typography, colours, density and this gesture change.',
    inApp: 'In the app', prev: 'Previous', next: 'Next',
    pageTitle: '{name} theme | Looty', pageDescription: '{line} Looty’s {name} theme, in light and dark.',
    lead: 'Looty in the {name} theme', whereH: 'Where to choose it', where: 'Choose it in your preferences, or let a workspace administrator choose it for the workspace. The host can also set the default for the whole instance.', docs: 'How themes are chosen',
    mini: { board: 'Board', todo: 'To do', doing: 'In progress', tasks: ['Write the release notes', 'Review the install guide', 'Plan the demo', 'Update the calendar'], my: 'My tasks', docs: 'Documents', cal: 'Calendar', mail: 'Mail' },
  },
}

const fr: typeof en = {
  menu: {
    button: 'Thème', label: 'Apparence de ce site', themes: 'Thème', mode: 'Mode', system: 'Système', light: 'Clair', dark: 'Sombre',
    note: 'Enregistré dans ce navigateur seulement.',
  },
  who: {
    kicker: 'Pour qui', h: 'Pour une personne, une équipe ou toute une structure',
    cards: [
      ['users', 'Les équipes', 'Tableaux partagés, documents écrits à plusieurs, rôles précis, invités et connexion unique avec votre annuaire.'],
      ['check', 'Chacun pour soi', 'Vos tâches, vos notes et votre agenda, sur l’ordinateur et le téléphone, même sans réseau.'],
      ['school', 'Études et enseignement', 'Les échéances Moodle à côté de vos tâches, des documents LaTeX et des notebooks Python ou R dans le navigateur.'],
    ],
  },
  teaser: {
    kicker: 'Thèmes', h: 'Dix thèmes, un seul Looty', p: 'Chaque espace peut choisir son thème, chaque personne peut choisir le sien. Tous existent en clair et en sombre. Ce site les porte aussi : essayez-en un depuis le menu Thème.',
    cta: 'Découvrir les thèmes',
  },
  featuresCta: 'Toutes les fonctionnalités',
  devices: { cta: 'Voir le hors ligne et les appareils' },
  features: {
    title: 'Fonctionnalités de Looty : tableaux, documents, agenda, mail et projets', description: 'Tout ce que fait Looty, domaine par domaine : tableaux kanban et tâches, documents collaboratifs, agenda CalDAV, mail, projets, rôles et invités, et applications hors ligne pour Android, Linux et Windows.',
    kicker: 'Fonctionnalités', h: 'Tout ce que fait Looty, domaine par domaine', sub: 'Des tâches au mail, en passant par les documents, l’agenda et les notebooks : chaque partie de l’application, telle que vous la verrez.',
    chapters: ['Tableaux', 'Mes tâches', 'Documents', 'Agenda', 'Mail', 'Projets', 'Équipes', 'Hors ligne'],
    ids: ['boards', 'my-tasks', 'documents', 'calendar', 'mail', 'projects', 'teams', 'offline'],
    jump: 'Aller à une section',
    boards: { h: 'Tableaux et tâches', p: 'Chaque projet a son tableau, en kanban, liste, frise ou calendrier. Les tâches portent assignés, étiquettes, priorités, échéances et sous-tâches.', ticks: ['Validation personne par personne', 'Glisser-déposer, raccourcis clavier et palette de commandes', 'Tout ce qui a une date apparaît dans votre calendrier'], alt: 'Tableau kanban à quatre colonnes', url: 'looty.example.org/w/acme/board/launch' },
    mine: { h: 'Mes tâches, tous espaces confondus', p: 'Un seul endroit pour tout ce qui vous attend, quel que soit l’espace, avec les échéances Moodle si vous suivez des cours.', ticks: ['Votre accueil réunit les événements du jour, vos tâches et vos documents', 'Un widget Android pour la journée', 'Des notifications, sur toutes les applications'], alt: 'L’accueil de Looty avec les événements du jour et les tâches', url: 'looty.example.org/w/acme' },
    docs: { h: 'Documents collaboratifs', p: 'Écrivez à plusieurs, en direct, avec le curseur de chacun. Formules, schémas, tableaux, code et contenus intégrés vivent dans la même page.', ticks: ['Partage par lien, ou avec les personnes de votre choix', 'Les invités peuvent être mentionnés et recevoir un accès limité', 'Modification hors ligne dans les applications, fusion au retour de la connexion'], alt: 'Document « plan de lancement » avec un encadré et un schéma', url: 'looty.example.org/w/acme/doc/launch-plan' },
    calendar: { h: 'Agenda et CalDAV', p: 'Vos événements, ceux de l’équipe et les échéances des tâches au même endroit. Un calendrier par tableau, des abonnements à vos autres agendas et un serveur CalDAV pour vos autres applications.', ticks: ['Événements et récurrences', 'Abonnements CalDAV et serveur CalDAV', 'Les échéances des tâches s’y affichent'], alt: 'Vue semaine du calendrier avec des événements récurrents', url: 'looty.example.org/w/acme/calendar' },
    mail: { h: 'Le mail à côté du travail', p: 'Lisez votre boîte mail près de vos tâches, documents et agenda, et transformez un message en tâche.', ticks: ['Connectez votre propre boîte avec les informations de votre fournisseur', 'Les mots de passe sont chiffrés sur votre instance', 'Les courriels de notification dépendent de l’administrateur'] },
    projects: { h: 'Projets : sites, LaTeX et notebooks', p: 'Petits sites web, documents LaTeX et notebooks Jupyter qui exécutent Python ou R dans le navigateur, ou sur votre propre PC.', ticks: ['Python et R dans le navigateur, sans rien installer', 'Connexion à un serveur Jupyter, ou à votre propre PC', 'Formules LaTeX dans les documents'] },
    teams: {
      h: 'Équipes, accès et sécurité', p: 'Gardez la main sur qui voit quoi, sans compliquer la vie de ceux qui travaillent.',
      cards: [['Rôles', 'Des rôles précis, et des membres en lecture seule, par espace.'], ['Invités', 'Les personnes extérieures ne voient que ce que vous partagez avec elles.'], ['Connexion unique', 'Fournisseurs OpenID Connect : votre annuaire garde les clés.'], ['Activité', 'Un fil d’activité et des notifications tiennent chacun informé.']],
    },
    offline: {
      h: 'Hors ligne, sur chaque appareil', p: 'Les applications gardent vos données sur l’appareil, vous laissent modifier sans connexion et se synchronisent au retour. Ce site les distribue ; elles se connectent à votre propre serveur Looty.',
      cards: [
        ['phone', 'Android 8 ou plus', 'Application native Kotlin sans services Google : notifications par UnifiedPush, widget d’écran d’accueil, partage vers Looty, édition hors ligne et mises à jour dans l’application.'],
        ['monitor', 'Linux', 'Une application de bureau légère avec icône de barre système, notifications, raccourcis globaux et mode hors ligne. Debian et Ubuntu se mettent à jour par apt ; Nix est aussi pris en charge.'],
        ['monitor', 'Windows 10 et 11', 'La même application de bureau, installée pour votre utilisateur seulement.'],
        ['globe', 'iPhone et iPad', 'Pas d’application App Store : ouvrez votre instance dans Safari et ajoutez-la à l’écran d’accueil. Elle s’ouvre en plein écran et peut envoyer des notifications.'],
      ],
      alt: 'L’application Android de Looty',
    },
    download: 'Télécharger les applications', host: 'Héberger Looty', demo: 'Essayer la démo',
  },
  themes: {
    title: 'Thèmes de Looty : dix styles, en clair et en sombre', description: 'Dix thèmes Looty, chacun en clair et en sombre : Nocturne, Sumi, Grille, Métro, Cocon, Riso, Surligneur, Départs, Tampon et Graphite. Parcourez-les et essayez-les sur ce site.',
    kicker: 'Thèmes', h: 'Dix thèmes, un seul Looty', sub: 'Tous les thèmes sont disponibles sur chaque instance. L’administrateur choisit celui de l’espace, chaque personne peut choisir le sien, en clair ou en sombre. Ouvrez-en un pour le voir en grand : la page le porte alors.',
    view: 'Voir le thème', all: 'Tous les thèmes', previewLabel: 'Aperçu de l’application dans le thème {name}', theme: 'Thème',
    use: 'Utiliser ce thème sur le site', used: 'Ce thème est utilisé sur le site', fonts: 'Polices', palette: 'Palette', modes: 'Clair et sombre',
    signature: 'La signature du thème', motion: 'Mouvement', signatureMore: 'Le reste ne bouge pas : mêmes écrans, mêmes raccourcis, mêmes contrôles. Seuls la typographie, les couleurs, la densité et ce geste changent.',
    inApp: 'Dans l’application', prev: 'Précédent', next: 'Suivant',
    pageTitle: 'Thème {name} | Looty', pageDescription: '{line} Le thème {name} de Looty, en clair et en sombre.',
    lead: 'Looty dans le thème {name}', whereH: 'Où le choisir', where: 'Choisissez-le dans vos préférences, ou laissez un administrateur de l’espace le choisir pour tout l’espace. L’hébergeur peut aussi fixer le défaut de toute l’instance.', docs: 'Comment les thèmes se choisissent',
    mini: { board: 'Tableau', todo: 'À faire', doing: 'En cours', tasks: ['Écrire les notes de version', 'Relire le guide d’installation', 'Préparer la démo', 'Mettre à jour l’agenda'], my: 'Mes tâches', docs: 'Documents', cal: 'Agenda', mail: 'Mail' },
  },
}

export const pg = { en, fr }
export const fmt = (s: string, vars: Record<string, string>) => s.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '')
export type { Lang }
