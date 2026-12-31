// Arrivée dans un espace : premiers choix, carte « Bien démarrer », aide à l'import.
export default {
  quickTask: { done: '« {title} » est terminée', moved: 'Échéance déplacée au {date}', cleared: 'Échéance retirée', postpone: 'Changer l’échéance' },
  start: {
    useTitle: 'Que voulez-vous faire dans Looty ?', useHint: 'Vos choix adaptent la barre latérale. Tout reste disponible dans Outils, et modifiable à tout moment.',
    uses: {
      notes: 'Pages, canevas et liens entre elles', projects: 'Tableaux, annonces et calendrier', personal: 'Mes tâches et mon agenda',
      study: 'Cours, fiches et entraînements', all: 'Tous les écrans dans la barre',
    },
    fromTitle: 'Partir de quoi ?', fromHint: 'Pour « {name} ». Vous pourrez toujours importer ou utiliser un modèle plus tard.',
    import: 'Importer', importHint: 'Depuis Notion, Obsidian, Trello, Outline ou des fichiers',
    empty: 'Commencer vide', emptyHint: 'L’espace s’ouvre sur l’accueil',
    template: 'Partir d’un modèle', next: 'Continuer', later: 'Passer',
  },
  welcome: {
    title: 'Bien démarrer', joined: 'Bienvenue dans {name}', progress: '{done} sur {total}', hide: 'Masquer',
    doc: 'Écrire un premier document', board: 'Créer un tableau de tâches', invite: 'Inviter quelqu’un', sidebar: 'Adapter la barre latérale',
    calendar: 'Relier un agenda', tasks: 'Voir vos tâches', modes: 'Choisir ce que vous modifiez', notify: 'Régler vos notifications',
  },
  adminSetup: {
    title: 'Finir la configuration', hint: 'Facultatif, dans l’ordre que vous voulez.', hide: 'Masquer',
    email: 'E-mails', emailHint: 'Invitations, notifications et mots de passe oubliés', push: 'Notifications push', pushHint: 'Demandent une adresse en HTTPS',
    updates: 'Nouvelles versions', updatesHint: 'Être prévenu quand une version sort', auth: 'Connexion avec un fournisseur', authHint: 'Google, Authentik, Keycloak… (OpenID Connect)',
    backups: 'Sauvegardes', backupsHint: 'Programmer une copie régulière', doctor: 'Lancer le diagnostic', done: 'Fait', todo: 'À faire',
  },
  importHelp: {
    from: 'D’où venez-vous ?', other: 'Autre', becomes: 'Ce que vous retrouverez',
    notion: {
      s1: 'Dans Notion : Paramètres, puis Exporter tout le contenu de l’espace. Pour une seule page : menu ••• puis Exporter.', s2: 'Choisissez « Markdown et CSV » et incluez les sous-pages.', s3: 'Déposez ici le fichier .zip reçu, sans le décompresser.',
      l1: 'Vos bases Notion deviendront des tables dans vos documents, pas des tableaux de tâches.', l2: 'Les vues, les filtres et les commentaires ne sont pas repris.',
    },
    obsidian: {
      s1: 'Fermez Obsidian, puis compressez le dossier de votre coffre en .zip.', s2: 'Déposez ici ce fichier .zip.',
      l1: 'Les liens [[entre notes]] et les images sont conservés.', l2: 'Les canevas et le contenu produit par des modules (Dataview…) ne sont pas repris.',
    },
    trello: {
      s1: 'Dans Trello, ouvrez le tableau, puis son menu : Imprimer, exporter et partager.', s2: 'Choisissez « Exporter en JSON », puis déposez ici le fichier.',
      l1: 'Le tableau devient un tableau de tâches : listes, cartes, étiquettes, checklists et commentaires.', l2: 'Les pièces jointes restent des liens vers Trello, et les cartes archivées ne sont pas reprises.',
    },
    outline: {
      s1: 'Dans Outline : Paramètres, puis Exporter.', s2: 'Choisissez JSON (ou Markdown), puis déposez ici le fichier .zip.',
      l1: 'L’arborescence, les images et les liens sont conservés.', l2: 'L’historique et les partages ne sont pas repris.',
    },
    others: {
      s1: 'Exportez vos documents en Markdown ou en HTML.', s2: 'Déposez les fichiers, ou un .zip pour garder les dossiers et les images.',
      l1: 'Chaque fichier devient un document, chaque dossier une page qui les regroupe.', l2: 'Les fichiers Word et PDF ne sont pas lus : exportez-les d’abord en HTML.',
    },
  },
}
