export default {
  slides: {
    types: { arrow: 'Arrow', icon: 'Icon', table: 'Table', code: 'Code block', math: 'Formula' },
    blocks: {
      addTable: 'Add a table', addCode: 'Add a code block', addMath: 'Add a formula (LaTeX)',
      addRow: 'Add a row', addCol: 'Add a column', delRow: 'Delete the row', delCol: 'Delete the column', header: 'Header row',
      tableLimit: 'A table can have at most 40 rows and 12 columns.', tableEdit: 'Table', cell: 'Row {row}, column {col}',
      language: 'Language', codeEdit: 'Code', mathEdit: 'LaTeX formula', codePlaceholder: 'Type or paste code',
    },
    collab: {
      commentElement: 'Comment on the selected element', commentSlide: 'Comment on this slide', onSlide: 'Slide {n}', onElement: 'Slide {n} · {name}', detached: 'Deleted element or slide',
      openComments: { one: '1 open comment thread', other: '{count} open comment threads' },
      editing: 'editing', historyHint: 'Restoring keeps the current state as a version and can be undone with Ctrl+Z.',
      restoreHint: 'The presentation will go back to the version of {time}. The current state is saved as a version first, and everyone sees the change.',
      differs: 'Different', notNow: 'Not in the deck now', compare: 'Compared with the current presentation: {changed} slides differ, {removed} slides added since would be removed.',
      grid: 'Show the grid and snap to it', zoomIn: 'Zoom in', zoomOut: 'Zoom out', fit: 'Fit the slide to the window', fitShort: 'Fit', actualSize: 'Actual size (100%)',
      addSection: 'Add a section starting at this slide', renameSection: 'Rename the section', removeSection: 'Remove the section (its slides are kept)', sectionName: 'Section name',
      addArrow: 'Add an arrow', heads: 'Arrowheads', head: { none: 'None', end: 'End', both: 'Both' },
      addIcon: 'Add an icon', iconTitle: 'Choose an icon', iconSearch: 'Search icons', iconNone: 'No icon found.',
    },
    kb: {
      list: 'Elements of the slide', hint: 'Tab selects the next element, the arrow keys move it, Enter edits it. Press ? for all shortcuts.',
      typeAlt: '{type}: {alt}', noAlt: '{type}, no alternative text', selected: '{label}, {n} of {total}', multi: '{count} elements selected',
      none: 'Selection cleared', editing: 'Editing: {label}', moved: 'Moved to {x}, {y}',
    },
    clip: {
      copied: { one: 'Copied 1 element', other: 'Copied {count} elements' }, copiedSlide: 'Copied the slide',
      pasted: { one: 'Pasted 1 element', other: 'Pasted {count} elements' }, pastedSlides: { one: 'Pasted 1 slide', other: 'Pasted {count} slides' },
      newer: 'This content was copied from a newer version of Looty. Reload the page, then try again.',
      tooLarge: 'This content is too large to paste: it exceeds the limits of a presentation.',
      invalid: 'This content cannot be pasted: it is damaged.',
      imagesLost: { one: '1 image could not be copied and was left out.', other: '{count} images could not be copied and were left out.' },
    },
  },
}
