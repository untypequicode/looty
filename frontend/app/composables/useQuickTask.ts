import { computed, reactive, type Ref } from 'vue'
import { useQueryClient } from '@tanstack/vue-query'
import type { MyTask, Task } from '~/types'
import { useAccess } from './useAccess'
import { api } from './api'
import { confirmBlockedTask } from './useBoard'
import { translate as t, useI18n } from './useI18n'
import { motion } from './useMotion'
import { upsertTaskInBoards } from './useRealtime'
import { toast } from './useToast'
import { wsKeys } from './useWorkspace'

/** État voulu des tâches cochées à l'instant : une même tâche peut figurer dans plusieurs panneaux. */
const wanted = reactive(new Map<string, boolean>())
/** Le temps de voir la coche avant que la ligne ne parte. */
const SETTLE = 450

/** Cocher ou reporter une de mes tâches depuis une liste, sans l'ouvrir. */
export function useQuickTask(wsId: Ref<string>) {
  const qc = useQueryClient()
  const { can, allows, mode, editing } = useAccess(wsId)
  const { formatDate } = useI18n()

  const refresh = (ws: string) => Promise.all([
    qc.invalidateQueries({ queryKey: wsKeys.myTasks(ws) }),
    qc.invalidateQueries({ queryKey: ['ws', ws, 'overview'] }),
  ])

  /** Tâche individuelle d'un autre : je ne peux pas valider à sa place. */
  const canCheck = (tk: MyTask) => can.value.validate && (tk.assigned_to_me || !tk.is_per_person)
  /** Un geste annulable, comme cocher : permis en lecture, pas quand la personne a verrouillé les tableaux. */
  const canPostpone = computed(() => allows('boards', 'edit') && (editing('boards') || mode('boards') !== 'restricted'))
  const isDone = (tk: MyTask) => wanted.get(tk.id) ?? tk.done_by_me

  async function toggle(id: string, done: boolean, ws: string) {
    wanted.set(id, done)
    try {
      await api(`/api/boards/tasks/${id}/toggle_validation`, { method: 'PUT' })
      await new Promise((r) => setTimeout(r, SETTLE))
      await refresh(ws)
      return true
    } catch {
      return false
    } finally {
      wanted.delete(id)
    }
  }
  async function check(tk: MyTask, el: Element) {
    if (wanted.has(tk.id)) return
    const ws = wsId.value
    const done = !tk.done_by_me
    if (tk.is_blocked && done && !(await confirmBlockedTask(tk.id))) return
    motion.pulse(el)
    if (await toggle(tk.id, done, ws) && done) {
      toast.success(t('quickTask.done', { title: tk.title }), { action: { label: t('trash.undo'), run: () => { void toggle(tk.id, false, ws) } } })
    }
  }

  async function setDue(id: string, due: string | null, ws: string) {
    qc.setQueriesData<MyTask[]>({ queryKey: wsKeys.myTasks(ws) }, (l) => l?.map((x) => (x.id === id ? { ...x, due_date: due } : x)))
    try {
      upsertTaskInBoards(qc, await api<Task>(`/api/boards/tasks/${id}`, { method: 'PUT', body: { due_date: due } }))
      return true
    } catch {
      return false
    } finally {
      void refresh(ws)
    }
  }
  async function postpone(tk: MyTask, due: string | null) {
    const ws = wsId.value
    const before = tk.due_date ?? null
    if (due === before) return
    if (await setDue(tk.id, due, ws)) {
      toast.success(due ? t('quickTask.moved', { date: formatDate(due) }) : t('quickTask.cleared'), { action: { label: t('trash.undo'), run: () => { void setDue(tk.id, before, ws) } } })
    }
  }
  return { canPostpone, canCheck, isDone, check, postpone }
}
