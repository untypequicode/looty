export default {
  errors: {
    portal_already_linked: 'Ce document est déjà dans le portail', portal_personal_item: 'Un document personnel ne peut pas être relié', portal_unsupported: 'Ce document ne peut pas être montré dans un portail',
    portal_own_page: 'Cette page appartient au portail : masquez-la, ou supprimez-la comme une page', portal_changed: 'Le portail a changé depuis l’aperçu : vérifiez de nouveau avant de publier', portal_too_many_items: 'Ce portail contient trop de documents',
    portal_personal: 'Partagez d’abord ce portail avec l’espace', portal_empty: 'Ajoutez au moins un document avant de publier', portal_quota: 'La place réservée aux portails de l’espace est pleine',
    portal_demo: 'Indisponible dans la démo', portal_accounts_required: 'Cette instance n’autorise que les portails réservés aux personnes qui ont un compte', portal_must_publish: 'Publiez de nouveau ce portail pour le remettre en ligne',
    portal_logo_type: 'Choisissez une image PNG, JPEG, WebP, GIF ou SVG', portal_logo_size: 'Le logo ne doit pas dépasser 2 Mo',
  },
  portal: {
    new: 'Portail', newTitle: 'Nouveau portail', untitled: 'Portail sans titre', loadError: 'Impossible de charger ce portail.',
    draftBanner: 'Aperçu : les visiteurs ne voient ces changements qu’après la publication.', backToCompose: 'Retour à la composition',
    tabs: { content: 'Contenu', look: 'Apparence', access: 'Accès' },
    state: {
      online: 'En ligne', offline: 'Hors ligne', never: 'Jamais publié', cut: 'Coupé',
      published: 'Version {n}, publiée {time} par {name}', publishedNoName: 'Version {n}, publiée {time}', neverHint: 'Personne ne le voit en dehors de l’espace.',
      cutHint: 'Son adresse ne répond plus.', mustPublish: 'Restauré ou déplacé : il faut le publier de nouveau.', personalHint: 'Ce portail est personnel. Partagez-le avec l’espace avant de le publier.',
      changes: { one: '1 changement à publier', other: '{count} changements à publier' }, siteChanges: 'Des réglages à publier', upToDate: 'Tout est publié',
    },
    preview: 'Aperçu', publish: 'Publier', open: 'Ouvrir le portail', copy: 'Copier l’adresse',
    add: { page: 'Nouvelle page', link: 'Relier un document', section: 'Section', pageHere: 'Nouvelle page ici', linkHere: 'Relier un document ici' },
    empty: 'Composez votre portail', emptyHint: 'Écrivez une page d’accueil, reliez des documents de l’espace, rangez-les par sections. Les visiteurs ne verront que ce que vous publiez.', readerHint: 'Ce portail est vide pour l’instant.',
    row: {
      open: 'Ouvrir le document', rename: 'Titre dans le portail', renameSection: 'Renommer la section', subpages: 'Avec ses sous-pages', hide: 'Ne pas publier', show: 'Publier de nouveau', up: 'Monter', down: 'Descendre', indent: 'Ranger dans l’élément au-dessus', outdent: 'Sortir d’un niveau',
      remove: 'Retirer du portail', removeSection: 'Supprimer la section', deletePage: 'Supprimer la page', hidden: 'Non publié', own: 'Page du portail', linked: 'Document de l’espace', withSubpages: { one: 'et sa sous-page', other: 'et ses {count} sous-pages' },
      unreadable: 'Document auquel vous n’avez pas accès', originally: 'Dans l’espace : {title}', more: 'Actions pour « {title} »', drag: 'Glissez pour ranger', titlePlaceholder: 'Vide : le titre du document',
      sectionPrompt: 'Nom de la section', sectionPlaceholder: 'Ex. Semestre 1',
    },
    status: { new: 'Nouveau', changed: 'Modifié', unchanged: 'Inchangé', kept: 'Garde sa version en ligne', left_out: 'Ne sera pas publié' },
    reason: {
      excluded: 'Décoché', no_right: 'Vous ne pouvez pas le modifier', trashed: 'À la corbeille', deleted: 'Supprimé de l’espace', moved: 'Déplacé vers un autre espace', personal: 'Devenu personnel', unsupported: 'Ne peut pas être montré dans un portail',
    },
    link: {
      title: 'Relier des documents', hint: 'Ils restent à leur place dans l’espace. Le portail en montre une copie, mise à jour quand vous publiez.', search: 'Rechercher un document', subpages: 'Inclure les sous-pages', subpagesHint: 'Celles ajoutées plus tard seront proposées à la publication suivante.',
      already: 'Déjà dans le portail', noRight: 'Vous ne pouvez pas le modifier', submit: { one: 'Relier 1 document', other: 'Relier {count} documents' }, submitNone: 'Relier', none: 'Aucun document à relier', noMatch: 'Aucun document ne correspond',
    },
    publishing: {
      title: 'Publier le portail', checking: 'Vérification de ce qui change…', failed: 'L’aperçu n’a pas pu être préparé.', retry: 'Réessayer',
      who: { link: 'Toute personne qui a l’adresse pourra lire ces documents, sans compte.', password: 'Toute personne qui a l’adresse et le mot de passe pourra lire ces documents, sans compte.', accounts: 'Seules les personnes connectées et autorisées pourront lire ces documents.' },
      first: { one: '1 document sera mis en ligne.', other: '{count} documents seront mis en ligne.' }, nothing: 'Rien n’a changé depuis la dernière publication.',
      include: 'Publier « {title} »', untick: 'Un document décoché garde sa version en ligne, s’il en a une.', showUnchanged: { one: 'Montrer aussi 1 document inchangé', other: 'Montrer aussi {count} documents inchangés' },
      removed: 'Ne seront plus en ligne', site: 'Le menu, l’ordre ou l’apparence changent.', submit: 'Publier', done: 'Le portail est en ligne', doneHint: 'Partagez cette adresse. Elle reste la même d’une publication à l’autre.', withdraw: 'Retirer aussitôt',
      notes: {
        boards: { one: '1 tableau de tâches retiré', other: '{count} tableaux de tâches retirés' }, agendas: { one: '1 agenda retiré', other: '{count} agendas retirés' }, mentions: { one: '1 personne citée par son nom', other: '{count} personnes citées par leur nom' },
        links: { one: '1 lien vers un document absent devient du texte', other: '{count} liens vers des documents absents deviennent du texte' }, external: { one: '1 contenu externe, chargé après un clic', other: '{count} contenus externes, chargés après un clic' },
        missing: { one: '1 image ou fichier introuvable', other: '{count} images ou fichiers introuvables' }, embeds: { one: '1 élément de l’espace retiré des diapositives', other: '{count} éléments de l’espace retirés des diapositives' },
        no_pdf: 'Pas encore de PDF : compilez le projet', site_project: 'Le site de cette page n’est pas publié, seul son texte l’est',
      },
      blockers: {
        demo: 'Publier est indisponible dans la démo.', personal: 'Ce portail est personnel. Partagez-le avec l’espace pour pouvoir le publier.', accounts_required: 'Cette instance n’autorise que les portails réservés aux personnes qui ont un compte. Changez l’accès.',
        empty: 'Il n’y a aucun document à mettre en ligne.', quota: 'La place réservée aux portails de l’espace est pleine. Un administrateur de l’espace peut l’augmenter.',
      },
    },
    look: {
      theme: 'Thème et couleur', themeHint: 'Le visiteur choisit seulement entre clair et sombre.', logo: 'Logo', logoHint: 'PNG, JPEG, WebP, GIF ou SVG, 2 Mo au plus.', logoAdd: 'Choisir une image', logoChange: 'Changer', logoRemove: 'Retirer',
      home: 'Page d’accueil', homeHint: 'Ce que le visiteur voit en arrivant.', homeFirst: 'Le premier document du menu', footer: 'Pied de page', footerHint: 'Un contact, une mention, une année. 500 caractères au plus.', footerPlaceholder: 'Ex. Cours de la promo 2026', credit: 'Afficher « Fait avec Looty »',
    },
    access: {
      address: 'Adresse', addressHint: 'Elle contient un code secret : la connaître suffit pour ouvrir le portail.', addressAfter: 'L’adresse répondra après la première publication.', renew: 'Changer l’adresse', renewTitle: 'Changer l’adresse du portail ?', renewMessage: 'L’ancienne adresse ne fonctionnera plus. Vous devrez envoyer la nouvelle aux personnes qui l’utilisent.', renewed: 'Nouvelle adresse prête',
      cut: 'Couper le portail', cutHint: 'Il ne répond plus, tout de suite et pour tout le monde. Vous pourrez le remettre en ligne.', cutTitle: 'Couper ce portail ?', cutMessage: 'Les visiteurs ne pourront plus l’ouvrir. Rien n’est supprimé : vous pourrez le remettre en ligne à la même adresse.', cutDone: 'Portail coupé', resume: 'Remettre en ligne', resumeHint: 'La dernière version publiée revient à la même adresse.', resumed: 'Portail de nouveau en ligne',
      noRight: 'Publier et régler l’accès demandent le droit de partager de l’espace.',
    },
    showing: {
      badge: { one: 'Dans 1 portail', other: 'Dans {count} portails' }, title: 'Montré dans', hint: 'Les visiteurs lisent la dernière copie publiée.', online: 'En ligne', kept: 'Dans une ancienne version seulement', withdraw: 'Retirer', withdrawTitle: 'Retirer ce document de « {title} » ?',
      withdrawMessage: 'Il disparaît aussitôt du portail, et de toutes ses versions gardées. Le document lui-même n’est pas touché.', withdrawn: 'Document retiré du portail',
    },
    external: { load: 'Charger {name}', hint: 'Le contenu vient de {host}.', image: 'Afficher l’image de {host}' },
    links: { title: 'Portails en ligne', hint: 'Mini-sites publiés depuis les espaces.', none: 'Aucun portail en ligne', published: 'publié {time} par {name}', cut: 'Couper', mode: { link: 'Lien secret', password: 'Mot de passe', accounts: 'Comptes' } },
    site: {
      portal: 'Portail', menu: 'Menu', contents: 'Documents', onThisPage: 'Sur cette page', around: 'Document précédent et suivant', skip: 'Aller au contenu', light: 'Mode clair', dark: 'Mode sombre', fold: 'Replier « {title} »', unfold: 'Déplier « {title} »',
      gone: 'Ce portail n’est pas disponible', goneHint: 'L’adresse a changé, ou le portail n’est plus en ligne. Demandez la bonne adresse à la personne qui vous l’a envoyée.', failed: 'Le chargement a échoué', failedHint: 'Vérifiez votre connexion, puis réessayez.', retry: 'Réessayer',
      docGone: 'Ce document n’est plus dans le portail', docGoneHint: 'Il a pu être retiré ou déplacé depuis.', home: 'Retour à l’accueil', empty: 'Ce portail est vide', emptyHint: 'Ses documents ont été retirés.', updated: 'Mis à jour le {date}', credit: 'Fait avec Looty',
    },
  },
}
