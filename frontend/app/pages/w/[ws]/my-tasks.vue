<script setup lang="ts">
import { CircleUserRound, CheckCircle2, Circle } from 'lucide-vue-next'
import { useLocalStorage } from '@vueuse/core'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import type { MyTask } from '~/types'
import { useMyTasks, useWorkspace, wsKeys } from '~/composables/useWorkspace'
import { confirmBlockedTask, useBoardQuery } from '~/composables/useBoard'
import { useAccess } from '~/composables/useAccess'
import { useI18n } from '~/composables/useI18n'
import { api } from '~/composables/api'
import { motion } from '~/composables/useMotion'

definePageMeta({ layout: 'workspace' })

const scope = useLocalStorage<'mine' | 'all'>('looty.myTasks.scope', 'mine')
const { data: tasks, isLoading } = useMyTasks(scope)
const { wsId, member } = useWorkspace()
const { t, formatDate } = useI18n()
const dueRel = useDueRel()
const qc = useQueryClient()
const route = useRoute()
const router = useRouter()
const { can } = useAccess(wsId)
const groupBy = ref<'due' | 'board'>('due')

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()

const groups = computed(() => {
  const list = tasks.value ?? []
  const map = new Map<string, { key: string; label: string; tone?: string; items: MyTask[] }>()
  const push = (key: string, label: string, item: MyTask, tone?: string) => {
    if (!map.has(key)) map.set(key, { key, label, tone, items: [] })
    map.get(key)!.items.push(item)
  }
  if (groupBy.value === 'board') {
    for (const tk of list) push(tk.board_id, tk.board_name, tk)
    return [...map.values()]
  }
  const today = startOfDay(new Date())
  for (const tk of list) {
    if (!tk.due_date) { push('none', t('myTasks.noDate'), tk); continue }
    const d = startOfDay(new Date(tk.due_date))
    if (d < today) push('overdue', t('myTasks.overdue'), tk, 'red')
    else if (d === today) push('today', t('date.today'), tk, 'orange')
    else if (d - today <= 7 * 86400000) push('week', t('myTasks.thisWeek'), tk)
    else push('later', t('myTasks.later'), tk)
  }
  const order = ['overdue', 'today', 'week', 'later', 'none']
  return order.filter((k) => map.has(k)).map((k) => map.get(k)!)
})

// Panneau de tâche : ouvert à droite de la liste via ?task=…, sans passer par le tableau.
const taskId = computed(() => (route.query.task as string) || null)
const order = computed(() => groups.value.flatMap((g) => g.items.map((x) => x.id)))
const { data: taskBoardId } = useQuery({
  queryKey: computed(() => ['ws', wsId.value, 'task-board', taskId.value]),
  queryFn: async () => (await api<{ board_id: string }>(`/api/boards/tasks/${taskId.value}`, { silent: true })).board_id,
  enabled: computed(() => !!taskId.value && !tasks.value?.some((x) => x.id === taskId.value)),
})
const panelBoardId = computed(() => (taskId.value ? tasks.value?.find((x) => x.id === taskId.value)?.board_id ?? taskBoardId.value ?? null : null))
const { data: panelBoard } = useBoardQuery(panelBoardId)
/** Clic sur la tâche déjà ouverte : le panneau se referme. */
const openTaskQuery = (id: string) => ({ query: { ...route.query, task: taskId.value === id ? undefined : id } })
function closeTask() {
  const { task: _t, ...rest } = route.query
  router.push({ query: rest })
}

const completing = ref<Set<string>>(new Set())
/** Tâche individuelle d'un autre : je ne peux pas valider à sa place. */
const canCheck = (tk: MyTask) => tk.assigned_to_me || !tk.is_per_person
const isDone = (tk: MyTask) => completing.value.has(tk.id) !== tk.done_by_me
async function complete(tk: MyTask, button: Element) {
  if (tk.is_blocked && !tk.done_by_me && !(await confirmBlockedTask(tk.id))) return
  completing.value = new Set([...completing.value, tk.id])
  motion.pulse(button)
  try {
    await api(`/api/boards/tasks/${tk.id}/toggle_validation`, { method: 'PUT' })
    setTimeout(() => qc.invalidateQueries({ queryKey: wsKeys.myTasks(wsId.value) }), 450)
  } catch {
    completing.value.delete(tk.id)
  }
}

const root = ref<HTMLElement | null>(null)
// La liste se décale en douceur quand le panneau s'ouvre ou se ferme (pas quand il change de tâche).
const PANEL_WIDTH = 940
const PANEL_MARGIN = 80
const panelOpen = computed(() => !!taskId.value)
watch([panelOpen, root], ([open, el], old) => {
  if (!el) return
  const was = old?.[1] ? old[0] : null
  if (was === open) return
  const area = el.parentElement
  const margin = parseFloat(getComputedStyle(el).paddingLeft)
  motion.reserve(el, open ? Math.min(PANEL_WIDTH, (area?.clientWidth ?? 0) - PANEL_MARGIN) : margin, was !== null)
}, { flush: 'post', immediate: true })

useListNav(root, {
  enabled: () => !panelOpen.value,
  actions: {
    x: (id, row) => {
      const tk = tasks.value?.find((x) => x.id === id)
      if (tk && canCheck(tk) && !completing.value.has(id)) complete(tk, row.querySelector('.mt-check') ?? row)
    },
  },
})

watch([groups, root], () => nextTick(() => root.value && motion.stagger(root.value.querySelectorAll('.mt-row'), { y: 4, each: 0.012 })), { once: true })
useHead({ title: () => t('nav.myTasks') })
</script>

<template>
  <div class="page">
    <AppPageHeader heading :crumbs="[{ label: t('nav.myTasks'), icon: CircleUserRound }]">
      <UiSegmented v-model="scope" :options="[{ value: 'mine', label: t('myTasks.mine') }, { value: 'all', label: t('myTasks.allPending') }]" />
      <UiSegmented v-model="groupBy" :options="[{ value: 'due', label: t('myTasks.byDue') }, { value: 'board', label: t('myTasks.byBoard') }]" />
    </AppPageHeader>
    <div class="mt-area">
    <div ref="root" class="mt">
      <div v-if="isLoading" class="mt-inner"><div v-for="i in 6" :key="i" class="skeleton" style="height: 38px; margin: 6px 0" /></div>
      <UiEmpty v-else-if="!tasks?.length" :icon="CheckCircle2" :title="scope === 'all' ? t('myTasks.emptyAll') : t('myTasks.empty')" :description="scope === 'all' ? '' : t('myTasks.emptyHint')" />
      <div v-else class="mt-inner">
        <div class="mt-head" aria-hidden="true">
          <span class="mt-h-sp" />
          <span class="mt-h-title">{{ t('myTasks.colTask') }}</span>
          <span v-if="groupBy === 'due'" class="mt-h-board">{{ t('myTasks.colBoard') }}</span>
          <span class="mt-h-labels">{{ t('myTasks.colLabels') }}</span>
          <span class="mt-h-col" />
          <span v-if="scope === 'all'" class="mt-h-people" />
          <span class="mt-h-due">{{ t('myTasks.colDue') }}</span>
        </div>
        <section v-for="g in groups" :key="g.key" class="mt-group">
          <h2 class="mt-group-title" :class="g.tone">{{ g.label }} <span class="faint tabular">{{ g.items.length }}</span></h2>
          <NuxtLink v-for="tk in g.items" :key="tk.id" :to="openTaskQuery(tk.id)" :data-task-id="tk.id" :data-nav-id="tk.id" class="mt-row" :class="{ done: isDone(tk), open: tk.id === taskId }">
            <button v-if="canCheck(tk)" class="mt-check" :aria-label="tk.done_by_me ? t('task.reopen') : t('task.markDone')" @click.prevent.stop="complete(tk, $event.currentTarget as Element)">
              <CheckCircle2 v-if="isDone(tk)" :size="16" class="ok" />
              <Circle v-else :size="16" />
            </button>
            <span v-else class="mt-check" />
            <TaskPriorityIcon :priority="tk.priority" :size="14" />
            <span class="mt-title truncate">{{ tk.title }}</span>
            <span class="mt-labels">
              <span v-for="l in tk.labels.slice(0, 3)" :key="l.id" class="mt-label" :style="{ '--label': l.color }"><span class="mt-dot" :style="{ background: l.color }" />{{ l.name }}</span>
              <span v-if="tk.labels.length > 3" class="mt-label">+{{ tk.labels.length - 3 }}</span>
            </span>
            <span v-if="tk.done_by_me" class="mt-mine">{{ t('myTasks.doneByMe') }}</span>
            <span v-if="scope === 'all'" class="mt-people">
              <UiAvatar v-for="a in tk.assignees.slice(0, 3)" :key="a" :name="member(a)?.name || '?'" :src="member(a)?.avatar_url" :size="18" />
            </span>
            <span class="mt-col">{{ tk.column_name }}</span>
            <span v-if="groupBy === 'due'" class="mt-board truncate">{{ tk.board_name }}</span>
            <span class="mt-due tabular"><UiFlap v-if="tk.due_date" :text="formatDate(tk.due_date)" /></span>
            <span v-if="dueRel(tk.due_date, isDone(tk))" class="due-rel" :data-rel="dueRel(tk.due_date, isDone(tk))!.kind">{{ dueRel(tk.due_date, isDone(tk))!.text }}</span>
          </NuxtLink>
        </section>
      </div>
    </div>
    <Transition :css="false" @enter="motion.panelRight.onEnter" @leave="motion.panelRight.onLeave">
      <TaskPanel v-if="taskId && panelBoard" :key="'panel'" :board="panelBoard" :task-id="taskId" :order="order" :can-write="can.editTasks" :can-validate="can.validate" @close="closeTask" @navigate="(id) => router.replace({ query: { ...route.query, task: id } })" />
    </Transition>
    </div>
  </div>
</template>

<style scoped>
.mt-labels { display: inline-flex; gap: 4px; flex: none; width: 120px; overflow: hidden; order: 3; }
.mt-label { display: inline-flex; align-items: center; gap: 5px; height: 20px; padding: 0 8px; border-radius: var(--r-full); border: 1px solid var(--border); font-size: 11.5px; font-weight: 500; color: var(--text-2); white-space: nowrap; }
.mt-dot { width: 7px; height: 7px; border-radius: 50%; flex: none; }
@media (max-width: 767px) { .mt-labels, .mt-h-labels { display: none; } }
.mt-area { position: relative; flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.mt-row.open { background: var(--bg-hover); }
.mt { flex: 1; overflow-y: auto; padding: 4px 20px 48px; }
.mt-inner { max-width: 1280px; margin: 0 auto; }
.mt-group { margin-top: 8px; }
.mt-group-title { display: flex; align-items: center; gap: 8px; margin: 0; padding: 16px 12px 6px; font-family: var(--font-display); font-size: 14px; font-weight: 600; color: var(--text); }
.mt-group-title .faint { font-family: var(--font); font-size: 12px; font-weight: 400; }
.mt-group-title.red { color: var(--red); }
.mt-group-title.orange { color: var(--orange); }
.mt-row {
  display: flex; align-items: center; gap: 12px; height: 42px; padding: 0 12px;
  border-bottom: 1px solid var(--border); transition: background var(--dur-fast), opacity var(--dur-slow);
}
.mt-row:hover { background: var(--bg-hover); }
.mt-row:focus-visible { outline-offset: -2px; }
.mt-row.done { opacity: 0.45; }
.mt-mine { font-size: var(--fs-sm); color: var(--accent-text, var(--accent)); flex: none; order: 4; }
.mt-people { display: flex; flex: none; width: 54px; order: 6; }
.mt-people > * + * { margin-left: -5px; }
.mt-row.done .mt-title { text-decoration: line-through; }
.mt-check { width: 22px; height: 22px; display: grid; place-items: center; color: var(--text-3); border-radius: 50%; flex: none; }
.mt-check:hover { color: var(--accent); }
.ok { color: var(--accent); }
.mt-title { flex: 1; min-width: 0; font-weight: 500; order: 1; }
.mt-col { font-size: var(--fs-sm); color: var(--text-3); padding: 1px 7px; border-radius: var(--r-full); border: 1px solid var(--border); flex: none; order: 5; width: 92px; box-sizing: border-box; text-align: center; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.mt-board { font-size: var(--fs-sm); color: var(--text-2); width: 150px; flex: none; order: 2; }
.due-rel { display: none; }
/* En-tête de colonnes : mêmes largeurs et même ordre que les lignes (case et priorité, titre, tableau, étiquettes, état, personnes, échéance). */
.mt-head { display: flex; align-items: center; gap: 12px; padding: 8px 12px; border-bottom: 1px solid var(--border); font-size: 11px; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--text-2); }
.mt-h-sp { flex: none; width: 48px; }
.mt-h-title { flex: 1; min-width: 0; order: 1; }
.mt-h-board { flex: none; width: 150px; order: 2; }
.mt-h-labels { flex: none; width: 120px; order: 3; }
.mt-h-col { flex: none; width: 92px; order: 5; }
.mt-h-people { flex: none; width: 54px; order: 6; }
.mt-h-due { flex: none; width: 90px; order: 7; }
.mt-due { font-size: var(--fs-sm); color: var(--text-2); flex: none; width: 90px; text-align: left; order: 7; }
@media (max-width: 639px) { .mt-board, .mt-col, .mt-people, .mt-head { display: none; } .mt { padding: 4px 8px 32px; } }
</style>
