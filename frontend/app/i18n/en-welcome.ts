export default {
  quickTask: { done: '“{title}” is done', moved: 'Due date moved to {date}', cleared: 'Due date removed', postpone: 'Change the due date' },
  start: {
    useTitle: 'What do you want to do in Looty?', useHint: 'Your choices shape the sidebar. Everything else stays in Tools, and you can change this at any time.',
    uses: {
      notes: 'Pages, canvases and the links between them', projects: 'Boards, announcements and calendar', personal: 'My tasks and my calendar',
      study: 'Courses, flashcards and training', all: 'Every screen in the sidebar',
    },
    fromTitle: 'Where do you want to start?', fromHint: 'For “{name}”. You can still import or use a template later.',
    import: 'Import', importHint: 'From Notion, Obsidian, Trello, Outline or files',
    empty: 'Start empty', emptyHint: 'The workspace opens on its home page',
    template: 'Start from a template', next: 'Continue', later: 'Skip',
  },
  welcome: {
    title: 'Getting started', joined: 'Welcome to {name}', progress: '{done} of {total}', hide: 'Hide',
    doc: 'Write a first document', board: 'Create a task board', invite: 'Invite someone', sidebar: 'Arrange the sidebar',
    calendar: 'Connect a calendar', tasks: 'See your tasks', modes: 'Choose what you edit', notify: 'Set your notifications',
  },
  adminSetup: {
    title: 'Finish the setup', hint: 'Optional, in any order.', hide: 'Hide',
    email: 'Email', emailHint: 'Invitations, notifications and forgotten passwords', push: 'Push notifications', pushHint: 'They need an HTTPS address',
    updates: 'New versions', updatesHint: 'Be told when a version is released', auth: 'Sign in with a provider', authHint: 'Google, Authentik, Keycloak… (OpenID Connect)',
    backups: 'Backups', backupsHint: 'Schedule a regular copy', doctor: 'Run the diagnostic', done: 'Done', todo: 'To do',
  },
  importHelp: {
    from: 'Where are you coming from?', other: 'Other', becomes: 'What you will find',
    notion: {
      s1: 'In Notion: Settings, then Export all workspace content. For a single page: the ••• menu, then Export.', s2: 'Choose “Markdown & CSV” and include subpages.', s3: 'Drop the .zip file here, without unpacking it.',
      l1: 'Your Notion databases will become tables in your documents, not task boards.', l2: 'Views, filters and comments are not carried over.',
    },
    obsidian: {
      s1: 'Close Obsidian, then compress your vault folder into a .zip.', s2: 'Drop that .zip file here.',
      l1: 'The [[links between notes]] and the images are kept.', l2: 'Canvases and content made by plugins (Dataview…) are not carried over.',
    },
    trello: {
      s1: 'In Trello, open the board, then its menu: Print, export and share.', s2: 'Choose “Export as JSON”, then drop the file here.',
      l1: 'The board becomes a task board: lists, cards, labels, checklists and comments.', l2: 'Attachments stay links to Trello, and archived cards are not carried over.',
    },
    outline: {
      s1: 'In Outline: Settings, then Export.', s2: 'Choose JSON (or Markdown), then drop the .zip file here.',
      l1: 'The tree, the images and the links are kept.', l2: 'History and sharing are not carried over.',
    },
    others: {
      s1: 'Export your documents as Markdown or HTML.', s2: 'Drop the files, or a .zip to keep folders and images.',
      l1: 'Each file becomes a document, each folder a page that groups them.', l2: 'Word and PDF files are not read: export them to HTML first.',
    },
  },
}
