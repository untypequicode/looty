export default {
  errors: {
    portal_already_linked: 'This document is already in the portal', portal_personal_item: 'A personal document cannot be linked', portal_unsupported: 'This document cannot be shown in a portal',
    portal_own_page: 'This page belongs to the portal: hide it, or delete it like any page', portal_changed: 'The portal changed since the preview: check again before publishing', portal_too_many_items: 'This portal holds too many documents',
    portal_personal: 'Share this portal with the workspace first', portal_empty: 'Add at least one document before publishing', portal_quota: 'The space set aside for this workspace’s portals is full',
    portal_demo: 'Not available in the demo', portal_accounts_required: 'This instance only allows portals for people with an account', portal_must_publish: 'Publish this portal again to put it back online',
    portal_logo_type: 'Choose a PNG, JPEG, WebP, GIF or SVG image', portal_logo_size: 'The logo must be 2 MB or less',
  },
  portal: {
    new: 'Portal', newTitle: 'New portal', untitled: 'Untitled portal', loadError: 'This portal could not be loaded.',
    draftBanner: 'Preview: visitors only see these changes once you publish.', backToCompose: 'Back to editing',
    tabs: { content: 'Content', look: 'Appearance', access: 'Access' },
    state: {
      online: 'Online', offline: 'Offline', never: 'Never published', cut: 'Taken offline',
      published: 'Version {n}, published {time} by {name}', publishedNoName: 'Version {n}, published {time}', neverHint: 'Nobody sees it outside the workspace.',
      cutHint: 'Its address no longer answers.', mustPublish: 'Restored or moved: it has to be published again.', personalHint: 'This portal is personal. Share it with the workspace before publishing.',
      changes: { one: '1 change to publish', other: '{count} changes to publish' }, siteChanges: 'Settings to publish', upToDate: 'Everything is published',
    },
    preview: 'Preview', publish: 'Publish', open: 'Open the portal', copy: 'Copy the address',
    add: { page: 'New page', link: 'Link a document', section: 'Section', pageHere: 'New page here', linkHere: 'Link a document here' },
    empty: 'Compose your portal', emptyHint: 'Write a home page, link documents from the workspace, group them in sections. Visitors only see what you publish.', readerHint: 'This portal is empty for now.',
    row: {
      open: 'Open the document', rename: 'Title in the portal', renameSection: 'Rename the section', subpages: 'With its sub-pages', hide: 'Do not publish', show: 'Publish again', up: 'Move up', down: 'Move down', indent: 'Put inside the item above', outdent: 'Move out one level',
      remove: 'Remove from the portal', removeSection: 'Delete the section', deletePage: 'Delete the page', hidden: 'Not published', own: 'Portal page', linked: 'Workspace document', withSubpages: { one: 'and its sub-page', other: 'and its {count} sub-pages' },
      unreadable: 'A document you cannot access', originally: 'In the workspace: {title}', more: 'Actions for “{title}”', drag: 'Drag to arrange', titlePlaceholder: 'Empty: the document’s title',
      sectionPrompt: 'Section name', sectionPlaceholder: 'E.g. Semester 1',
    },
    status: { new: 'New', changed: 'Changed', unchanged: 'Unchanged', kept: 'Keeps its online version', left_out: 'Will not be published' },
    reason: {
      excluded: 'Unticked', no_right: 'You cannot edit it', trashed: 'In the trash', deleted: 'Deleted from the workspace', moved: 'Moved to another workspace', personal: 'Now personal', unsupported: 'Cannot be shown in a portal',
    },
    link: {
      title: 'Link documents', hint: 'They stay where they are in the workspace. The portal shows a copy, updated when you publish.', search: 'Search for a document', subpages: 'Include sub-pages', subpagesHint: 'Sub-pages added later will be offered at the next publication.',
      already: 'Already in the portal', noRight: 'You cannot edit it', submit: { one: 'Link 1 document', other: 'Link {count} documents' }, submitNone: 'Link', none: 'No document to link', noMatch: 'No document matches',
    },
    publishing: {
      title: 'Publish the portal', checking: 'Checking what changes…', failed: 'The preview could not be prepared.', retry: 'Try again',
      who: { link: 'Anyone with the address can read these documents, without an account.', password: 'Anyone with the address and the password can read these documents, without an account.', accounts: 'Only signed-in people who are allowed can read these documents.' },
      first: { one: '1 document will go online.', other: '{count} documents will go online.' }, nothing: 'Nothing has changed since the last publication.',
      include: 'Publish “{title}”', untick: 'An unticked document keeps its online version, if it has one.', showUnchanged: { one: 'Also show 1 unchanged document', other: 'Also show {count} unchanged documents' },
      removed: 'No longer online', site: 'The menu, the order or the appearance changes.', submit: 'Publish', done: 'The portal is online', doneHint: 'Share this address. It stays the same from one publication to the next.', withdraw: 'Withdraw now',
      notes: {
        boards: { one: '1 task board removed', other: '{count} task boards removed' }, agendas: { one: '1 agenda removed', other: '{count} agendas removed' }, mentions: { one: '1 person mentioned by name', other: '{count} people mentioned by name' },
        links: { one: '1 link to a missing document becomes text', other: '{count} links to missing documents become text' }, external: { one: '1 external item, loaded after a click', other: '{count} external items, loaded after a click' },
        missing: { one: '1 image or file not found', other: '{count} images or files not found' }, embeds: { one: '1 workspace item removed from the slides', other: '{count} workspace items removed from the slides' },
        no_pdf: 'No PDF yet: compile the project', site_project: 'The website of this page is not published, only its text is',
      },
      blockers: {
        demo: 'Publishing is not available in the demo.', personal: 'This portal is personal. Share it with the workspace to publish it.', accounts_required: 'This instance only allows portals for people with an account. Change the access.',
        empty: 'There is no document to put online.', quota: 'The space set aside for this workspace’s portals is full. A workspace administrator can raise it.',
      },
    },
    look: {
      theme: 'Theme and colour', themeHint: 'Visitors only choose between light and dark.', logo: 'Logo', logoHint: 'PNG, JPEG, WebP, GIF or SVG, 2 MB at most.', logoAdd: 'Choose an image', logoChange: 'Change', logoRemove: 'Remove',
      home: 'Home page', homeHint: 'What visitors see first.', homeFirst: 'The first document of the menu', footer: 'Footer', footerHint: 'A contact, a notice, a year. 500 characters at most.', footerPlaceholder: 'E.g. Courses of the class of 2026', credit: 'Show “Made with Looty”',
    },
    access: {
      address: 'Address', addressHint: 'It contains a secret code: knowing it is enough to open the portal.', addressAfter: 'The address will answer after the first publication.', renew: 'Change the address', renewTitle: 'Change the portal’s address?', renewMessage: 'The old address will stop working. You will have to send the new one to the people who use it.', renewed: 'New address ready',
      cut: 'Take the portal offline', cutHint: 'It stops answering, at once and for everyone. You can put it back online later.', cutTitle: 'Take this portal offline?', cutMessage: 'Visitors will no longer be able to open it. Nothing is deleted: you can put it back online at the same address.', cutDone: 'Portal taken offline', resume: 'Put back online', resumeHint: 'The last published version comes back at the same address.', resumed: 'Portal back online',
      noRight: 'Publishing and setting the access need the workspace’s sharing right.',
    },
    showing: {
      badge: { one: 'In 1 portal', other: 'In {count} portals' }, title: 'Shown in', hint: 'Visitors read the last published copy.', online: 'Online', kept: 'Only in an older version', withdraw: 'Withdraw', withdrawTitle: 'Withdraw this document from “{title}”?',
      withdrawMessage: 'It disappears from the portal at once, and from every version kept. The document itself is not touched.', withdrawn: 'Document withdrawn from the portal',
    },
    external: { load: 'Load {name}', hint: 'This content comes from {host}.', image: 'Show the image from {host}' },
    links: { title: 'Portals online', hint: 'Small websites published from the workspaces.', none: 'No portal online', published: 'published {time} by {name}', cut: 'Take offline', mode: { link: 'Secret link', password: 'Password', accounts: 'Accounts' } },
    site: {
      portal: 'Portal', menu: 'Menu', contents: 'Documents', onThisPage: 'On this page', around: 'Previous and next document', skip: 'Skip to content', light: 'Light mode', dark: 'Dark mode', fold: 'Collapse “{title}”', unfold: 'Expand “{title}”',
      gone: 'This portal is not available', goneHint: 'The address has changed, or the portal is no longer online. Ask the person who sent it to you for the right address.', failed: 'Loading failed', failedHint: 'Check your connection, then try again.', retry: 'Try again',
      docGone: 'This document is no longer in the portal', docGoneHint: 'It may have been withdrawn or moved since.', home: 'Back to the home page', empty: 'This portal is empty', emptyHint: 'Its documents have been withdrawn.', updated: 'Updated on {date}', credit: 'Made with Looty',
    },
  },
}
