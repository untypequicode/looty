// Textes des pages ajoutées par la refonte : sélecteur de thème, accueil enrichi, fonctionnalités, thèmes.
// Tout vient du README et de la documentation du dépôt : aucun client, chiffre ni témoignage inventé.
import type { Lang } from './i18n'

const en = {
  menu: {
    button: 'Theme', label: 'Appearance of this site', themes: 'Theme', mode: 'Mode', system: 'System', light: 'Light', dark: 'Dark',
    note: 'Saved in this browser only.',
  },
  home: {
    hero: {
      pre: 'Tasks, documents and calendar for your team in ', em: 'one calm place', post: '.',
      lead: 'Kanban, collaborative documents, calendar and mail in one place. Free, on your own server, with apps that work offline.',
      download: 'Get the app', features: 'See the features', demo: 'Try the demo',
      facts: ['Free, GPL-3.0', 'Android, Linux, Windows', 'Works offline'],
    },
    who: {
      h: ['For one person, a team ', 'or a whole organisation', '.'],
      cards: [
        ['Teams', 'Shared boards, documents written together, fine-grained roles, guests and single sign-on with your directory.'],
        ['On your own', 'Your tasks, notes and calendar on the computer and the phone, even without a network.'],
        ['Studies and teaching', 'Moodle deadlines beside your tasks, LaTeX documents and Python notebooks in the browser.'],
      ] as [string, string][],
    },
    work: {
      h: ['All your team’s work, ', 'in one place', '.'],
      p: 'Tasks, documents, calendar and mail answer each other: an email becomes a task, a due date shows up in the calendar.',
      boards: { h: 'A board for every project', p: 'Kanban, list, timeline or calendar, on the same tasks.', ticks: ['People, labels, priorities, sub-tasks', 'Validation by each person concerned', 'Moodle assignments beside your tasks'], alt: 'A Looty board with four columns of tasks' },
      docs: { h: 'Documents you write together', p: 'Live editing with everyone’s cursor, formulas, diagrams, tables and code.', ticks: ['Sharing by link or with chosen people', 'Comments and mentions', 'Guests without an account'], alt: 'A Looty document with a callout, a list and a table' },
      cta: 'All the features',
    },
    devices: {
      h: ['On all your devices, ', 'even offline', '.'],
      p: 'The apps keep your data on the device, let you edit without a network and sync when you are back.',
      alt: 'The Looty Android app, My tasks screen',
      cards: [
        ['phone', 'Android 8+', 'No Google services, widget, UnifiedPush notifications', '/download/android'],
        ['monitor', 'Linux', '.deb package with a signed apt repository, or Nix', '/download/linux'],
        ['monitor', 'Windows 10 and 11', 'Installer for the current user', '/download/windows'],
        ['globe', 'iPhone and iPad', 'Web app to add to the home screen', '/docs/use/apps/#iphone-and-ipad'],
      ] as [string, string, string, string][],
      cli: { h: 'In a terminal', p: 'Tasks, agenda and Markdown pages from the command line. One line to install or update.', unix: 'Linux and macOS', windows: 'Windows, in PowerShell', guide: 'Read the guide' },
    },
    themes: { h: ['Ten themes, ', 'one Looty', '.'], p: 'Each workspace picks its theme and each person can pick their own. All of them come in light and dark.', cta: 'Discover the themes' },
    host: {
      h: ['At home, ', 'on your server', '.'],
      p: 'Looty is free software and installs with Docker. Each app simply asks for your server’s address.',
      comment: '# Get and start Looty',
      generator: 'Configuration generator', guide: 'Hosting guide', source: 'Source code',
      facts: [
        ['Free', 'Open source code under the GPL-3.0 licence.'],
        ['Single sign-on', 'OpenID Connect to plug in your directory.'],
        ['Fine-grained roles', 'Read-only members, guests, activity log.'],
        ['English and French', 'Light and dark themes.'],
      ] as [string, string][],
    },
  },
  features: {
    title: 'Looty features: boards, documents, calendar, mail and projects', description: 'Everything Looty does: kanban boards and tasks, collaborative docs, slides, a CalDAV calendar, mail, projects and offline Android, Linux and Windows apps.',
    kicker: 'Features', h: 'Everything Looty does, area by area', sub: 'From tasks to mail, through documents, the calendar and notebooks: each part of the app, as you will see it.',
    chapters: ['Boards', 'My tasks', 'Documents', 'Calendar', 'Mail', 'Projects', 'Presentations', 'Teams', 'Offline'],
    ids: ['boards', 'my-tasks', 'documents', 'calendar', 'mail', 'projects', 'presentations', 'teams', 'offline'],
    jump: 'Jump to a section',
    boards: { h: 'Boards and tasks', p: 'Each project has its board, as kanban, list, timeline or calendar. Tasks carry assignees, labels, priorities, due dates and sub-tasks.', ticks: ['Validation person by person', 'Drag and drop, keyboard shortcuts and a command palette', 'Everything with a date shows up in your calendar'], alt: 'A kanban board with four columns', url: 'looty.example.org/w/acme/board/launch' },
    mine: { h: 'My tasks, across workspaces', p: 'One place for everything that waits for you, whichever workspace it comes from, with Moodle deadlines if you follow courses.', ticks: ['Your home page gathers today’s events, your tasks and documents', 'An Android widget for the day', 'Notifications, on every app'], alt: 'The Looty home page with today’s events and tasks', url: 'looty.example.org/w/acme' },
    docs: { h: 'Collaborative documents', p: 'Write together, live, with everyone’s cursor. Formulas, diagrams, tables, code and embeds live in the same page.', ticks: ['Share by link, or with exactly the people you choose', 'Guests can be mentioned and given limited access', 'Edit offline in the apps; changes merge when you reconnect'], alt: 'A launch plan document with a callout and a diagram', url: 'looty.example.org/w/acme/doc/launch-plan' },
    calendar: { h: 'Calendar and CalDAV', p: 'Your events, your team’s and task deadlines in one place. A calendar per board, subscriptions to your other calendars and a CalDAV server for your other apps.', ticks: ['Events and recurrence', 'CalDAV subscriptions and a CalDAV server', 'Task due dates appear on it'], alt: 'Week view of the calendar with recurring events', url: 'looty.example.org/w/acme/calendar' },
    mail: { h: 'Mail alongside your work', p: 'Read your mailbox next to your tasks, documents and calendar, and turn a message into a task.', ticks: ['Connect your own mailbox with your provider’s details', 'Passwords are stored encrypted on your instance', 'Notification emails are up to the administrator'] },
    projects: { h: 'Projects: websites, LaTeX and notebooks', p: 'Small websites, LaTeX documents and Jupyter notebooks that run Python or R in the browser, or on your own PC.', ticks: ['Python and R in the browser, with nothing to install', 'Connect a Jupyter server, or your own PC', 'LaTeX formulas in documents'] },
    slides: { h: 'Presentations, built together', p: 'Make slide decks as a page of your workspace, edit them live with your team and present them from the browser, with a presenter view.', ticks: ['Layouts, themes, charts, diagrams and LaTeX formulas', 'Speaker notes, presenter view and a laser pointer', 'Import PowerPoint and OpenDocument files, export to PowerPoint, images, PDF and a web page'], caption: 'Editing a slide, then starting the slide show', link: 'Presentations guide' },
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
    guide: 'Guide', download: 'Get the apps', host: 'Host Looty', demo: 'Try the demo',
  },
  themes: {
    title: 'Looty themes: ten looks, in light and dark', description: 'Ten Looty themes in light and dark: Nocturne, Sumi, Grid, Metro, Cocoon, Riso, Highlighter, Departures, Stamp and Graphite. Try each one live on this site.',
    kicker: 'Themes', h: 'Ten themes, one Looty', sub: 'Every theme is available on every instance. The administrator picks the workspace’s, each person can pick their own, in light or dark. Open one to see it full size: the page then wears it.',
    view: 'See the theme', all: 'All themes', previewLabel: 'Preview of the app in the {name} theme', theme: 'Theme',
    use: 'Use this theme on the site', used: 'This theme is used on the site', fonts: 'Fonts', palette: 'Palette', modes: 'Light and dark',
    signature: 'The theme’s signature', motion: 'Motion', signatureMore: 'The rest does not move: same screens, same shortcuts, same controls. Only typography, colours, density and this gesture change.',
    inApp: 'In the app', prev: 'Previous', next: 'Next',
    pageTitle: '{name} theme · Looty in light and dark', pageDescription: '{line} Looty’s {name} theme, in light and dark.',
    lead: 'Looty in the {name} theme', whereH: 'Where to choose it', where: 'Choose it in your preferences, or let a workspace administrator choose it for the workspace. The host can also set the default for the whole instance.', docs: 'How themes are chosen',
    mini: { board: 'Board', todo: 'To do', doing: 'In progress', tasks: ['Write the release notes', 'Review the install guide', 'Plan the demo', 'Update the calendar'], my: 'My tasks', docs: 'Documents', cal: 'Calendar', mail: 'Mail' },
  },
}

const fr: typeof en = {
  menu: {
    button: 'Thème', label: 'Apparence de ce site', themes: 'Thème', mode: 'Mode', system: 'Système', light: 'Clair', dark: 'Sombre',
    note: 'Enregistré dans ce navigateur seulement.',
  },
  home: {
    hero: {
      pre: 'Tâches, documents et agenda pour votre équipe dans ', em: 'un seul endroit calme', post: '.',
      lead: 'Kanban, documents collaboratifs, calendrier et mail au même endroit. Libre, sur votre propre serveur, avec des apps qui fonctionnent hors ligne.',
      download: 'Télécharger l’app', features: 'Voir les fonctionnalités', demo: 'Essayer la démo',
      facts: ['Libre, GPL-3.0', 'Android, Linux, Windows', 'Fonctionne hors ligne'],
    },
    who: {
      h: ['Pour une personne, une équipe ', 'ou toute une structure', '.'],
      cards: [
        ['Les équipes', 'Tableaux partagés, documents écrits à plusieurs, rôles fins, invités et connexion unique avec votre annuaire.'],
        ['Chacun pour soi', 'Vos tâches, vos notes et votre agenda, sur l’ordinateur et le téléphone, même sans réseau.'],
        ['Études et enseignement', 'Les échéances Moodle à côté de vos tâches, des documents LaTeX et des notebooks Python dans le navigateur.'],
      ],
    },
    work: {
      h: ['Tout le travail de l’équipe, ', 'au même endroit', '.'],
      p: 'Les tâches, les documents, l’agenda et le mail se répondent : un mail devient une tâche, une échéance apparaît dans le calendrier.',
      boards: { h: 'Des tableaux pour chaque projet', p: 'Kanban, liste, chronologie ou calendrier, sur les mêmes tâches.', ticks: ['Personnes, étiquettes, priorités, sous-tâches', 'Validation par chaque personne concernée', 'Rendus Moodle à côté de vos tâches'], alt: 'Un tableau Looty avec quatre colonnes de tâches' },
      docs: { h: 'Des documents écrits ensemble', p: 'Édition en direct avec les curseurs de chacun, formules, diagrammes, tableaux et code.', ticks: ['Partage par lien ou avec des personnes choisies', 'Commentaires et mentions', 'Invités sans compte'], alt: 'Un document Looty avec un encadré, une liste et un tableau' },
      cta: 'Toutes les fonctionnalités',
    },
    devices: {
      h: ['Sur tous vos appareils, ', 'même hors ligne', '.'],
      p: 'Les apps gardent vos données sur l’appareil, vous laissent modifier sans réseau et synchronisent au retour.',
      alt: 'L’application Android de Looty, écran Mes tâches',
      cards: [
        ['phone', 'Android 8+', 'Sans services Google, widget, notifications UnifiedPush', '/download/android'],
        ['monitor', 'Linux', 'Paquet .deb avec dépôt apt signé, ou Nix', '/download/linux'],
        ['monitor', 'Windows 10 et 11', 'Installateur pour l’utilisateur courant', '/download/windows'],
        ['globe', 'iPhone et iPad', 'App web à ajouter à l’écran d’accueil', '/fr/docs/use/apps/#iphone-et-ipad'],
      ],
      cli: { h: 'Dans un terminal', p: 'Tâches, agenda et pages Markdown en ligne de commande. Une ligne pour installer ou mettre à jour.', unix: 'Linux et macOS', windows: 'Windows, dans PowerShell', guide: 'Lire le guide' },
    },
    themes: { h: ['Dix thèmes, ', 'un seul Looty', '.'], p: 'Chaque espace choisit son thème, chaque personne peut choisir le sien. Tous existent en clair et en sombre.', cta: 'Découvrir les thèmes' },
    host: {
      h: ['Chez vous, ', 'sur votre serveur', '.'],
      p: 'Looty est libre et s’installe avec Docker. Chaque app demande simplement l’adresse de votre serveur.',
      comment: '# Récupérer et lancer Looty',
      generator: 'Générateur de configuration', guide: 'Guide d’hébergement', source: 'Code source',
      facts: [
        ['Libre', 'Code ouvert sous licence GPL-3.0.'],
        ['Connexion unique', 'OpenID Connect pour brancher votre annuaire.'],
        ['Rôles fins', 'Membres en lecture seule, invités, journal d’activité.'],
        ['Anglais et français', 'Thèmes clair et sombre.'],
      ],
    },
  },
  features: {
    title: 'Fonctionnalités de Looty : tableaux, documents, agenda et mail', description: 'Tout ce que fait Looty : tableaux kanban, tâches, documents collaboratifs, présentations, agenda CalDAV, mail, projets et apps hors ligne Android, Linux, Windows.',
    kicker: 'Fonctionnalités', h: 'Tout ce que fait Looty, domaine par domaine', sub: 'Des tâches au mail, en passant par les documents, l’agenda et les notebooks : chaque partie de l’application, telle que vous la verrez.',
    chapters: ['Tableaux', 'Mes tâches', 'Documents', 'Agenda', 'Mail', 'Projets', 'Présentations', 'Équipes', 'Hors ligne'],
    ids: ['boards', 'my-tasks', 'documents', 'calendar', 'mail', 'projects', 'presentations', 'teams', 'offline'],
    jump: 'Aller à une section',
    boards: { h: 'Tableaux et tâches', p: 'Chaque projet a son tableau, en kanban, liste, frise ou calendrier. Les tâches portent assignés, étiquettes, priorités, échéances et sous-tâches.', ticks: ['Validation personne par personne', 'Glisser-déposer, raccourcis clavier et palette de commandes', 'Tout ce qui a une date apparaît dans votre calendrier'], alt: 'Tableau kanban à quatre colonnes', url: 'looty.example.org/w/acme/board/launch' },
    mine: { h: 'Mes tâches, tous espaces confondus', p: 'Un seul endroit pour tout ce qui vous attend, quel que soit l’espace, avec les échéances Moodle si vous suivez des cours.', ticks: ['Votre accueil réunit les événements du jour, vos tâches et vos documents', 'Un widget Android pour la journée', 'Des notifications, sur toutes les applications'], alt: 'L’accueil de Looty avec les événements du jour et les tâches', url: 'looty.example.org/w/acme' },
    docs: { h: 'Documents collaboratifs', p: 'Écrivez à plusieurs, en direct, avec le curseur de chacun. Formules, schémas, tableaux, code et contenus intégrés vivent dans la même page.', ticks: ['Partage par lien, ou avec les personnes de votre choix', 'Les invités peuvent être mentionnés et recevoir un accès limité', 'Modification hors ligne dans les applications, fusion au retour de la connexion'], alt: 'Document « plan de lancement » avec un encadré et un schéma', url: 'looty.example.org/w/acme/doc/launch-plan' },
    calendar: { h: 'Agenda et CalDAV', p: 'Vos événements, ceux de l’équipe et les échéances des tâches au même endroit. Un calendrier par tableau, des abonnements à vos autres agendas et un serveur CalDAV pour vos autres applications.', ticks: ['Événements et récurrences', 'Abonnements CalDAV et serveur CalDAV', 'Les échéances des tâches s’y affichent'], alt: 'Vue semaine du calendrier avec des événements récurrents', url: 'looty.example.org/w/acme/calendar' },
    mail: { h: 'Le mail à côté du travail', p: 'Lisez votre boîte mail près de vos tâches, documents et agenda, et transformez un message en tâche.', ticks: ['Connectez votre propre boîte avec les informations de votre fournisseur', 'Les mots de passe sont chiffrés sur votre instance', 'Les courriels de notification dépendent de l’administrateur'] },
    projects: { h: 'Projets : sites, LaTeX et notebooks', p: 'Petits sites web, documents LaTeX et notebooks Jupyter qui exécutent Python ou R dans le navigateur, ou sur votre propre PC.', ticks: ['Python et R dans le navigateur, sans rien installer', 'Connexion à un serveur Jupyter, ou à votre propre PC', 'Formules LaTeX dans les documents'] },
    slides: { h: 'Présentations, construites ensemble', p: 'Créez des diaporamas comme une page de votre espace, modifiez-les en direct avec votre équipe et présentez-les depuis le navigateur, avec une vue présentateur.', ticks: ['Dispositions, thèmes, graphiques, schémas et formules LaTeX', 'Notes de l’orateur, vue présentateur et pointeur laser', 'Import de fichiers PowerPoint et OpenDocument, export en PowerPoint, images, PDF et page web'], caption: 'Modifier une diapositive, puis lancer le diaporama', link: 'Guide des présentations' },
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
    guide: 'Guide', download: 'Télécharger les applications', host: 'Héberger Looty', demo: 'Essayer la démo',
  },
  themes: {
    title: 'Thèmes de Looty : dix styles, en clair et en sombre', description: 'Dix thèmes Looty en clair et en sombre : Nocturne, Sumi, Grille, Métro, Cocon, Riso, Surligneur, Départs, Tampon et Graphite. Essayez-les en direct ici.',
    kicker: 'Thèmes', h: 'Dix thèmes, un seul Looty', sub: 'Tous les thèmes sont disponibles sur chaque instance. L’administrateur choisit celui de l’espace, chaque personne peut choisir le sien, en clair ou en sombre. Ouvrez-en un pour le voir en grand : la page le porte alors.',
    view: 'Voir le thème', all: 'Tous les thèmes', previewLabel: 'Aperçu de l’application dans le thème {name}', theme: 'Thème',
    use: 'Utiliser ce thème sur le site', used: 'Ce thème est utilisé sur le site', fonts: 'Polices', palette: 'Palette', modes: 'Clair et sombre',
    signature: 'La signature du thème', motion: 'Mouvement', signatureMore: 'Le reste ne bouge pas : mêmes écrans, mêmes raccourcis, mêmes contrôles. Seuls la typographie, les couleurs, la densité et ce geste changent.',
    inApp: 'Dans l’application', prev: 'Précédent', next: 'Suivant',
    pageTitle: 'Thème {name} · Looty en clair et en sombre', pageDescription: '{line} Le thème {name} de Looty, en clair et en sombre.',
    lead: 'Looty dans le thème {name}', whereH: 'Où le choisir', where: 'Choisissez-le dans vos préférences, ou laissez un administrateur de l’espace le choisir pour tout l’espace. L’hébergeur peut aussi fixer le défaut de toute l’instance.', docs: 'Comment les thèmes se choisissent',
    mini: { board: 'Tableau', todo: 'À faire', doing: 'En cours', tasks: ['Écrire les notes de version', 'Relire le guide d’installation', 'Préparer la démo', 'Mettre à jour l’agenda'], my: 'Mes tâches', docs: 'Documents', cal: 'Agenda', mail: 'Mail' },
  },
}

export const pg = { en, fr }
export const fmt = (s: string, vars: Record<string, string>) => s.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '')
export type { Lang }
