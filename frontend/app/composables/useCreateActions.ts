import { computed, type Component } from 'vue'
import { CalendarPlus, FilePlus2, Kanban, SquarePen, Upload } from 'lucide-vue-next'
import { useAccess, type Area, type LevelName } from './useAccess'
import { usePages } from './usePages'
import { useUi } from './useUi'
import { useWorkspaceId } from './useWorkspace'
import { translate as t } from './useI18n'

export interface CreateAction { id: 'task' | 'doc' | 'board' | 'event' | 'import'; label: string; icon: Component; shortcut?: string; keywords?: string; run: () => void }

/**
 * Tout ce qui se crée depuis n'importe quel écran (bouton « + », palette). Créer passe le domaine en
 * édition s'il était en lecture ; un domaine verrouillé (mode restreint) reste à déverrouiller d'abord.
 */
export function useCreateActions() {
  const wsId = useWorkspaceId()
  const { allows, mode, editing, setEditing } = useAccess(wsId)
  const { createAndOpen } = usePages()
  const { openCreateTask, openCreateEvent, createBoardOpen, importOpen } = useUi()
  const possible = (a: Area, l: LevelName) => allows(a, l) && (editing(a) || mode(a) !== 'restricted')
  const start = (a: Area, run: () => void) => () => {
    if (!editing(a)) setEditing(a, true)
    run()
  }
  return computed<CreateAction[]>(() => [
    ...(possible('boards', 'edit') ? [{ id: 'task' as const, label: t('task.new'), icon: SquarePen, shortcut: 'C', run: start('boards', () => openCreateTask()) }] : []),
    ...(possible('docs', 'edit') ? [{ id: 'doc' as const, label: t('docs.new'), icon: FilePlus2, run: start('docs', () => createAndOpen()) }] : []),
    ...(possible('boards', 'manage') ? [{ id: 'board' as const, label: t('board.new'), icon: Kanban, run: start('boards', () => (createBoardOpen.value = true)) }] : []),
    ...(possible('calendar', 'edit') ? [{ id: 'event' as const, label: t('event.newTitle'), icon: CalendarPlus, keywords: 'calendar calendrier agenda rendez-vous meeting réunion', run: start('calendar', () => openCreateEvent()) }] : []),
    ...(possible('docs', 'edit') ? [{ id: 'import' as const, label: t('shell.import'), icon: Upload, keywords: 'import importer notion obsidian trello outline markdown csv zip', run: start('docs', () => (importOpen.value = true)) }] : []),
  ])
}
