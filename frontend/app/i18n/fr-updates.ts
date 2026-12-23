export default {
  updateCheck: {
    title: 'Mises à jour', label: 'Prévenir des nouvelles versions',
    hint: 'Looty demande à GitHub, toutes les 6 heures, si une version plus récente existe. Les super-administrateurs sont prévenus une fois par version.',
    locked: 'Réglage fixé sur le serveur par LOOTY_UPDATE_CHECK.',
    askTitle: 'Être prévenu des nouvelles versions de Looty ?',
    askHint: 'Les nouvelles versions corrigent des bugs et des failles. Sans ce réglage, rien ne signale qu’une mise à jour est prête.',
    pointNotify: 'Une notification à chaque nouvelle version, avec les nouveautés et la marche à suivre.',
    pointNotifyEmail: 'Une notification et un e-mail à chaque nouvelle version, avec les nouveautés et la marche à suivre.',
    pointManual: 'Looty ne se met jamais à jour tout seul : vous choisissez quand.',
    pointPrivacy: 'Le serveur interroge seulement la liste des versions sur GitHub. Aucune donnée de votre instance n’est envoyée.',
    yes: 'Me prévenir', no: 'Non merci',
    on: 'Vous serez prévenu des nouvelles versions', off: 'Vous pourrez l’activer dans Administration > Instance',
    howTo: 'Comment mettre à jour',
  },
  inbox: { kinds: { app_update: 'Une nouvelle version de Looty est disponible' } },
  settings: {
    notify: {
      ev: { app_update: 'Une nouvelle version de Looty est disponible' },
      evHint: { app_update: 'Pour les super-administrateurs, si la vérification est activée dans Administration > Instance.' },
    },
  },
}
