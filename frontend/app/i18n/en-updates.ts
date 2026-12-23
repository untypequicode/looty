export default {
  updateCheck: {
    title: 'Updates', label: 'Tell me about new versions',
    hint: 'Looty asks GitHub every 6 hours whether a newer version exists. Super administrators hear about each version once.',
    locked: 'Set on the server by LOOTY_UPDATE_CHECK.',
    askTitle: 'Hear about new versions of Looty?',
    askHint: 'New versions fix bugs and security issues. Without this setting, nothing tells you an update is ready.',
    pointNotify: 'One notification for each new version, with what changed and how to update.',
    pointNotifyEmail: 'One notification and one email for each new version, with what changed and how to update.',
    pointManual: 'Looty never updates itself: you choose when.',
    pointPrivacy: 'The server only reads the list of versions on GitHub. No data from your instance is sent.',
    yes: 'Tell me', no: 'No thanks',
    on: 'You will hear about new versions', off: 'You can turn it on in Administration > Instance',
    howTo: 'How to update',
  },
  inbox: { kinds: { app_update: 'A new version of Looty is available' } },
  settings: {
    notify: {
      ev: { app_update: 'A new version of Looty is available' },
      evHint: { app_update: 'For super administrators, when the check is on in Administration > Instance.' },
    },
  },
}
