import { computed, ref, watch, type Component, type Ref } from 'vue'
import { BellRing, CalendarDays, CircleCheckBig, FilePlus2, Kanban, LockOpen, PanelLeftDashed, UserPlus } from 'lucide-vue-next'
import { useAccess } from './useAccess'
import { useCreateActions } from './useCreateActions'
import { useMemberPrefs } from './usePrefs'
import { useSidebarLayout } from './useSidebarLayout'
import { links, useWorkspace } from './useWorkspace'
import { translate as t } from './useI18n'

interface Prefs { welcome?: boolean; welcomeDone?: string[]; sidebar?: unknown; modesChosen?: boolean; [k: string]: unknown }
export interface WelcomeStep { id: string; label: string; icon: Component; done: boolean; run: () => void }

/** « Sur quoi travaillez-vous ? », ouvert depuis la carte. */
export const workOnOpen = ref(false)

/**
 * « Bien démarrer » : quelques actions pour qui vient d'arriver dans un espace, selon qu'il l'a créé ou rejoint.
 * Une action se coche quand son résultat existe ; celles qui n'en laissent pas (voir ses tâches), au clic.
 */
export function useWelcome(wsId: Ref<string>) {
  const { prefs, loaded, update } = useMemberPrefs<Prefs>(wsId)
  const { workspace, members, boards, pages } = useWorkspace(wsId)
  const { editableAreas, can } = useAccess(wsId)
  const { customizeOpen } = useSidebarLayout(wsId)
  const create = useCreateActions()
  const clicked = (id: string) => !!prefs.value?.welcomeDone?.includes(id)
  const mark = (id: string) => { if (!clicked(id)) update({ welcomeDone: [...(prefs.value?.welcomeDone ?? []), id] }) }
  const settings = (id: string, at: string) => () => { mark(id); navigateTo(links.settings(wsId.value, at)) }
  const making = (id: 'doc' | 'board') => create.value.find((a) => a.id === id)

  const creator = computed(() => workspace.data.value?.role === 'owner')
  const steps = computed<WelcomeStep[]>(() => {
    const doc = making('doc'), board = making('board')
    const sidebar = { id: 'sidebar', label: t('welcome.sidebar'), icon: PanelLeftDashed, done: !!prefs.value?.sidebar || clicked('sidebar'), run: () => { mark('sidebar'); customizeOpen.value = true } }
    if (creator.value) return [
      ...(doc ? [{ id: 'doc', label: t('welcome.doc'), icon: FilePlus2, done: !!pages.data.value?.length, run: doc.run }] : []),
      ...(board ? [{ id: 'board', label: t('welcome.board'), icon: Kanban, done: !!boards.data.value?.length, run: board.run }] : []),
      workspace.data.value?.personal
        ? { id: 'calendar', label: t('welcome.calendar'), icon: CalendarDays, done: clicked('calendar'), run: settings('calendar', 'calendars') }
        : { id: 'invite', label: t('welcome.invite'), icon: UserPlus, done: (members.data.value?.length ?? 0) > 1 || clicked('invite'), run: settings('invite', 'members') },
      sidebar,
    ]
    return [
      ...(can.value.seeBoards ? [{ id: 'tasks', label: t('welcome.tasks'), icon: CircleCheckBig, done: clicked('tasks'), run: () => { mark('tasks'); navigateTo(links.myTasks(wsId.value)) } }] : []),
      ...(editableAreas.value.length ? [{ id: 'modes', label: t('welcome.modes'), icon: LockOpen, done: !!prefs.value?.modesChosen, run: () => { workOnOpen.value = true } }] : []),
      { id: 'notify', label: t('welcome.notify'), icon: BellRing, done: clicked('notify'), run: settings('notify', 'notifications') },
      sidebar,
    ]
  })
  const ready = computed(() => loaded.value && !!workspace.data.value && members.isSuccess.value && boards.isSuccess.value && pages.isSuccess.value)
  const shown = computed(() => ready.value && prefs.value?.welcome === true && steps.value.some((s) => !s.done))
  const hide = () => update({ welcome: false })
  // Tout est fait : la carte ne revient plus, même si un document est supprimé ensuite.
  watch(() => ready.value && prefs.value?.welcome === true && steps.value.every((s) => s.done), (all) => { if (all) hide() }, { immediate: true })
  return { steps, shown, hide, creator }
}
