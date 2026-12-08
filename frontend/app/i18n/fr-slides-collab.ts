export default {
  slides: {
    types: { arrow: 'Flèche', icon: 'Icône', table: 'Tableau', code: 'Bloc de code', math: 'Formule' },
    blocks: {
      addTable: 'Ajouter un tableau', addCode: 'Ajouter un bloc de code', addMath: 'Ajouter une formule (LaTeX)',
      addRow: 'Ajouter une ligne', addCol: 'Ajouter une colonne', delRow: 'Supprimer la ligne', delCol: 'Supprimer la colonne', header: 'Ligne d’en-tête',
      tableLimit: 'Un tableau compte au plus 40 lignes et 12 colonnes.', tableEdit: 'Tableau', cell: 'Ligne {row}, colonne {col}',
      language: 'Langage', codeEdit: 'Code', mathEdit: 'Formule LaTeX', codePlaceholder: 'Saisissez ou collez du code',
    },
    collab: {
      commentElement: 'Commenter l’élément sélectionné', commentSlide: 'Commenter cette diapositive', onSlide: 'Diapositive {n}', onElement: 'Diapositive {n} · {name}', detached: 'Élément ou diapositive supprimé',
      openComments: { one: '1 fil de commentaires ouvert', other: '{count} fils de commentaires ouverts' },
      editing: 'modifie', historyHint: 'La restauration garde l’état actuel comme version et s’annule avec Ctrl+Z.',
      restoreHint: 'La présentation reviendra à la version du {time}. L’état actuel est d’abord enregistré comme version, et tout le monde voit le changement.',
      differs: 'Différente', notNow: 'Absente aujourd’hui', compare: 'Comparé à la présentation actuelle : {changed} diapositives diffèrent, {removed} diapositives ajoutées depuis seraient retirées.',
      grid: 'Afficher la grille et s’y aimanter', zoomIn: 'Zoom avant', zoomOut: 'Zoom arrière', fit: 'Ajuster la diapositive à la fenêtre', fitShort: 'Ajuster', actualSize: 'Taille réelle (100 %)',
      addSection: 'Ajouter une section à partir de cette diapositive', renameSection: 'Renommer la section', removeSection: 'Retirer la section (ses diapositives sont conservées)', sectionName: 'Nom de la section',
      addArrow: 'Ajouter une flèche', heads: 'Pointes', head: { none: 'Aucune', end: 'Fin', both: 'Les deux' },
      addIcon: 'Ajouter une icône', iconTitle: 'Choisir une icône', iconSearch: 'Rechercher une icône', iconNone: 'Aucune icône trouvée.',
    },
    kb: {
      list: 'Éléments de la diapositive', hint: 'Tab sélectionne l’élément suivant, les flèches le déplacent, Entrée le modifie. Appuyez sur ? pour tous les raccourcis.',
      typeAlt: '{type} : {alt}', noAlt: '{type}, sans texte alternatif', selected: '{label}, {n} sur {total}', multi: '{count} éléments sélectionnés',
      none: 'Sélection effacée', editing: 'Modification : {label}', moved: 'Déplacé en {x}, {y}',
    },
    clip: {
      copied: { one: '1 élément copié', other: '{count} éléments copiés' }, copiedSlide: 'Diapositive copiée',
      pasted: { one: '1 élément collé', other: '{count} éléments collés' }, pastedSlides: { one: '1 diapositive collée', other: '{count} diapositives collées' },
      newer: 'Ce contenu a été copié depuis une version plus récente de Looty. Rechargez la page, puis réessayez.',
      tooLarge: 'Ce contenu est trop volumineux pour être collé : il dépasse les limites d’une présentation.',
      invalid: 'Ce contenu ne peut pas être collé : il est endommagé.',
      imagesLost: { one: '1 image n’a pas pu être copiée et a été laissée de côté.', other: '{count} images n’ont pas pu être copiées et ont été laissées de côté.' },
    },
  },
}
