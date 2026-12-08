export default {
  attachments: { title: 'Attachments', drop: 'Drop files here or click to upload', deleteTitle: 'Delete this attachment?' },
  board: {
    dueRel: { today: 'Today', late: 'Late', done: 'Done', cancelled: 'Void', in: 'D-{n}' },
    addColumn: 'Add column', addTask: 'Add task', columnName: 'Column name', display: 'Display',
    automations: 'Automations', settings: 'Board settings', exportCsv: 'Export as CSV', doneColumn: '“Done” column',
    doneColumnHint: 'Completed tasks are moved there automatically, and go back to their column when reopened.',
    noDoneColumn: 'None', autoValidate: 'Complete on move', autoValidateHint: 'Dropping a task in the “Done” column marks it as completed.',
    applySubtasks: 'Apply to sub-tasks', applySubtasksHint: 'Completed sub-tasks also follow the move rule.',
    markAsDone: '“Done” column', newLabel: 'New label…', noLabels: 'No labels on this board', labelColor: 'Label colour',
    emptyColumn: 'No tasks', quickAddHint: 'to create · Esc to close',
    notFound: 'Board not found', notFoundHint: 'It may have been deleted, or you don’t have access.',
    views: { board: 'Board', list: 'List', timeline: 'Timeline' },
  },
  comments: {
    activity: 'Activity', showHistory: 'History', placeholder: 'Leave a comment… (@ to mention)', send: 'Comment',
    edited: 'edited', deleteTitle: 'Delete this comment?', empty: 'No comments yet. Write the first one below.',
  },
  filters: {
    clear: 'Clear all', searchTasks: 'Search tasks…', completed: 'Completed tasks', doneShow: 'Show', doneHide: 'Hide', doneMine: 'Hide mine',
    showSubtasks: 'Show sub-tasks as cards', showing: '{shown} of {total}', wontDoHint: 'Only the tasks you marked "I won\'t do this".', unassigned: 'Unassigned',
    due: { overdue: 'Overdue', today: 'Today', week: 'This week', none: 'No due date' },
  },
  boardSort: {
    label: 'Sort', by: 'Sort: {key}', direction: 'Order',
    keys: {
      manual: 'Manual order', due: 'Due date', start: 'Start date', created: 'Created', updated: 'Last updated',
      priority: 'Priority', title: 'Title', status: 'Status', assignee: 'Assignee', label: 'Label', group: 'Group', wontdo: "My won't do",
    },
    dir: {
      date: { asc: 'Earliest first', desc: 'Latest first' }, text: { asc: 'A → Z', desc: 'Z → A' },
      wontdo: { asc: 'My "Won\'t do" first', desc: 'My "Won\'t do" last' },
      priority: { asc: 'Urgent first', desc: 'Low first' }, status: { asc: 'To do first', desc: 'Done first' },
    },
    manualHint: 'Drag and drop cards to reorder them.',
    sortedHint: 'Tasks without a value stay at the bottom. A card dropped in another column follows the sort there.',
  },
  history: {
    created: 'created the task', moved: 'moved from {from} to {to}', completed: 'completed the task', reopened: 'reopened the task',
    assigned: 'assigned {name}', unassigned: 'unassigned {name}', labelAdded: 'added label {name}', labelRemoved: 'removed label {name}',
    attached: 'attached {name}', renamed: 'renamed to “{title}”', description: 'updated the description',
    priority: 'set priority to {p}', due: 'set the due date to {date}', dueRemoved: 'removed the due date', updated: 'updated the task',
    restore: 'Restore this version', restoreTitle: 'Restore this version?', restoreMessage: 'The current value will be replaced (the change stays in the history).',
  },
  task: {
    stampDone: 'Approved', stampCancelled: 'Cancelled', stampLate: 'Overdue',
    moveToBoard: 'Move to board', movedToBoard: 'Task moved to “{name}”', boardHasNoColumn: 'This board has no column yet',
    addSubtask: 'Add sub-task', subtasks: 'Sub-tasks', subtaskPlaceholder: 'Sub-task title… (Enter)',
    assignees: 'Assignees', copyId: 'Copy ID', createdAgo: 'Created {time}', updatedAgo: 'Updated {time}', noDate: 'No date',
    wontDo: "I won't do this", wontDoState: "Won't do", wontDoAll: "Won't be done", pending: 'Pending', validated: 'Validated', perPerson: 'Per-person validation', perPersonHint: 'Each assignee validates on their own.',
    priority: 'Priority', reopen: 'Reopen', requireAll: 'Everyone must validate', startDate: 'Start', status: 'Status', unassigned: 'Unassigned',
    fullForm: 'Full form', quickForm: 'Quick create',
  },
  timeline: {
    days: 'Days', weeks: 'Weeks', hint: 'Drag a bar to move it, its edges to resize.',
    unscheduled: 'Unscheduled', clickToSchedule: 'Click to schedule on this date',
  },
  taskRepeat: {
    label: 'Repeat', none: 'Does not repeat', daily: 'Every day', weekly: 'Every week', biweekly: 'Every two weeks',
    monthly: 'Every month', yearly: 'Every year', needsDate: 'Give the task a due date first.',
    hint: 'Once done, the task comes back with its dates moved forward.',
  },
  taskReminder: {
    label: 'Reminders', default: 'My default reminder', defaultShort: 'Default ({when})', none: 'No reminder', atDue: 'At the due date',
    hoursBefore: { one: '{count} hour before', other: '{count} hours before' }, daysBefore: { one: '{count} day before', other: '{count} days before' },
    weeksBefore: { one: '{count} week before', other: '{count} weeks before' }, minutesBefore: { one: '{count} minute before', other: '{count} minutes before' },
    addDate: 'Add an exact date', needsDate: 'Give the task a due date first.', hint: 'You and the other assignees are notified (and by email if enabled), and your calendar app rings too.',
  },
}
