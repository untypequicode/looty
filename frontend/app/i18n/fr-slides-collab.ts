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
  },
}
