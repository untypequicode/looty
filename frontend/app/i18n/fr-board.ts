export default {
  attachments: { title: 'Pièces jointes', drop: 'Déposez des fichiers ici ou cliquez pour importer', deleteTitle: 'Supprimer cette pièce jointe ?' },
  board: {
    dueRel: { today: 'Auj.', late: 'Retard', done: 'Fait', cancelled: 'Annulé', in: 'J-{n}' },
    addColumn: 'Ajouter une colonne', addTask: 'Ajouter une tâche', columnName: 'Nom de la colonne', display: 'Affichage',
    automations: 'Automatisations', settings: 'Paramètres du tableau', exportCsv: 'Exporter en CSV', doneColumn: 'Colonne « Terminé »',
    doneColumnHint: 'Les tâches terminées y sont déplacées automatiquement, et retournent à leur colonne si on les rouvre.',
    noDoneColumn: 'Aucune', autoValidate: 'Valider en déplaçant', autoValidateHint: 'Déposer une tâche dans la colonne « Terminé » la marque comme terminée.',
    applySubtasks: 'Appliquer aux sous-tâches', applySubtasksHint: 'Les sous-tâches terminées suivent aussi la règle de déplacement.',
    markAsDone: 'Colonne « Terminé »', newLabel: 'Nouveau label…', noLabels: 'Aucun label sur ce tableau', labelColor: 'Couleur du label',
    emptyColumn: 'Aucune tâche', quickAddHint: 'pour créer · Échap pour fermer',
    notFound: 'Tableau introuvable', notFoundHint: 'Il a peut-être été supprimé ou vous n’y avez pas accès.',
    views: { board: 'Tableau', list: 'Liste', timeline: 'Chronologie' },
  },
  comments: {
    activity: 'Activité', showHistory: 'Historique', placeholder: 'Laisser un commentaire… (@ pour mentionner)', send: 'Commenter',
    edited: 'modifié', deleteTitle: 'Supprimer ce commentaire ?', empty: 'Aucun commentaire pour l’instant. Écrivez le premier ci-dessous.',
  },
  filters: {
    clear: 'Tout effacer', searchTasks: 'Rechercher une tâche…', completed: 'Tâches terminées', doneShow: 'Afficher', doneHide: 'Masquer', doneMine: 'Masquer les miennes',
    showSubtasks: 'Afficher les sous-tâches comme cartes', showing: '{shown} sur {total}', wontDoHint: 'Seulement les tâches que vous avez marquées « Je ne ferai pas ».', unassigned: 'Non assignée',
    due: { overdue: 'En retard', today: 'Aujourd’hui', week: 'Cette semaine', none: 'Sans échéance' },
  },
  boardSort: {
    label: 'Trier', by: 'Tri : {key}', direction: 'Ordre',
    keys: {
      manual: 'Ordre manuel', due: 'Échéance', start: 'Date de début', created: 'Date de création', updated: 'Dernière modification',
      priority: 'Priorité', title: 'Titre', status: 'Statut', assignee: 'Personne assignée', label: 'Label', group: 'Groupe', wontdo: 'Je ne ferai pas (les miennes)',
    },
    dir: {
      date: { asc: 'Plus tôt d’abord', desc: 'Plus tard d’abord' }, text: { asc: 'A → Z', desc: 'Z → A' },
      wontdo: { asc: 'Mes « Je ne ferai pas » d’abord', desc: 'Mes « Je ne ferai pas » à la fin' },
      priority: { asc: 'Urgente d’abord', desc: 'Basse d’abord' }, status: { asc: 'À faire d’abord', desc: 'Terminées d’abord' },
    },
    manualHint: 'Glissez-déposez les cartes pour les réordonner.',
    sortedHint: 'Les tâches sans valeur restent en bas. Une carte déposée dans une autre colonne y suit le tri.',
  },
  history: {
    created: 'a créé la tâche', moved: 'a déplacé de {from} vers {to}', completed: 'a terminé la tâche', reopened: 'a rouvert la tâche',
    assigned: 'a assigné {name}', unassigned: 'a retiré {name}', labelAdded: 'a ajouté le label {name}', labelRemoved: 'a retiré le label {name}',
    attached: 'a joint {name}', renamed: 'a renommé en « {title} »', description: 'a modifié la description',
    priority: 'a changé la priorité : {p}', due: 'a fixé l’échéance au {date}', dueRemoved: 'a retiré l’échéance', updated: 'a modifié la tâche',
    restore: 'Restaurer cette version', restoreTitle: 'Restaurer cette version ?', restoreMessage: 'La valeur actuelle sera remplacée (l’opération reste dans l’historique).',
  },
  task: {
    stampDone: 'Validé', stampCancelled: 'Annulé', stampLate: 'En retard',
    moveToBoard: 'Déplacer vers un tableau', movedToBoard: 'Tâche déplacée dans « {name} »', boardHasNoColumn: 'Ce tableau n’a encore aucune colonne',
    addSubtask: 'Ajouter une sous-tâche', subtasks: 'Sous-tâches', subtaskPlaceholder: 'Titre de la sous-tâche… (Entrée)',
    assignees: 'Assignés', copyId: 'Copier l’identifiant', createdAgo: 'Créée {time}', updatedAgo: 'Modifiée {time}', noDate: 'Aucune date',
    wontDo: 'Je ne ferai pas', wontDoState: 'Ne fera pas', wontDoAll: 'Ne sera pas faite', pending: 'En attente', validated: 'Validé', perPerson: 'Validation par personne', perPersonHint: 'Chaque assigné valide de son côté.',
    priority: 'Priorité', reopen: 'Rouvrir', requireAll: 'Tous doivent valider', startDate: 'Début', status: 'Statut', unassigned: 'Non assignée',
    fullForm: 'Formulaire complet', quickForm: 'Création rapide',
  },
  timeline: {
    days: 'Jours', weeks: 'Semaines', hint: 'Glissez une barre pour la déplacer, ses bords pour la redimensionner.',
    unscheduled: 'Non planifiées', clickToSchedule: 'Cliquez pour planifier à cette date',
  },
  taskRepeat: {
    label: 'Répétition', none: 'Ne se répète pas', daily: 'Chaque jour', weekly: 'Chaque semaine', biweekly: 'Toutes les deux semaines',
    monthly: 'Chaque mois', yearly: 'Chaque année', needsDate: 'Donnez d’abord une échéance à la tâche.',
    hint: 'Une fois terminée, la tâche revient avec ses dates décalées.',
  },
  taskReminder: {
    label: 'Rappels', default: 'Mon rappel par défaut', defaultShort: 'Par défaut ({when})', none: 'Aucun rappel', atDue: 'À l’échéance',
    hoursBefore: { one: '{count} heure avant', other: '{count} heures avant' }, daysBefore: { one: '{count} jour avant', other: '{count} jours avant' },
    weeksBefore: { one: '{count} semaine avant', other: '{count} semaines avant' }, minutesBefore: { one: '{count} minute avant', other: '{count} minutes avant' },
    addDate: 'Ajouter une date précise', needsDate: 'Donnez d’abord une échéance à la tâche.', hint: 'Les personnes assignées sont notifiées (et par e-mail si activé), et votre agenda sonne aussi.',
  },
}
