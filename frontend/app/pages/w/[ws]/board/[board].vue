<script setup lang="ts">
import { Kanban, Columns3, List, GanttChart, Settings2, MoreHorizontal, Link2, Trash2, Pencil, Plus, SearchX, ExternalLink, CircleCheck, Clock, Mail, Signal, UserRound, Tag, CalendarDays, ArrowRightLeft, CalendarRange, ChartColumn, FileSpreadsheet, ListTree, Puzzle, RefreshCw, Github, Webhook } from 'lucide-vue-next'
import { useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { boardKey } from '~/composables/useRealtime'
import type { OriginFilter } from '~/utils/boardFilters'
import type { Task, Priority, BoardExtension } from '~/types'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { useBoardQuery, useBoardActions, allTasks, positionBetween, confirmBlocked } from '~/composables/useBoard'
import { useBoardFilters } from '~/composables/useBoardFilters'
import { useBoardSelection } from '~/composables/useBoardSelection'
import { indexTasks, openBlockers } from '~/utils/taskLinks'
import { confirmDialog } from '~/composables/useConfirm'
import { hasOwnCard } from '~/utils/taskTree'
import { isWorkflowActive } from '~/utils/workflow'
import { useAccess } from '~/composables/useAccess'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useAppHandoff } from '~/composables/useAppHandoff'
import { useBoards } from '~/composables/useBoards'
import { useBoardMail, useMyIntake } from '~/composables/useMailIntake'
import { useAuth } from '~/composables/useAuth'
import { useUi, usePageCommands, type PageCommand } from '~/composables/useUi'
import { useShortcuts } from '~/composables/useShortcuts'
import { useI18n } from '~/composables/useI18n'
import { motion } from '~/composables/useMotion'
import { toast } from '~/composables/useToast'

definePageMeta({ layout: 'workspace' })

const route = useRoute()
const router = useRouter()
const { t, locale } = useI18n()
const { wsId, isAdmin, members } = useWorkspace()
const { openInAppItems } = useAppHandoff()
const openAside = useOpenAside(wsId)
// Droits du rôle et mode d'édition personnel (tableaux).
const { can, allows } = useAccess(wsId)
const canWrite = computed(() => can.value.editTasks)
const canValidate = computed(() => can.value.validate)
const canManage = computed(() => can.value.manageBoards)
const { user } = useAuth()
const { openCreateTask } = useUi()
const qc = useQueryClient()
const { renameBoard, deleteBoard } = useBoards()

const boardId = computed(() => route.params.board as string)
const { data: board, isLoading, error } = useBoardQuery(boardId)
const actions = useBoardActions(boardId)
const filters = useBoardFilters(board)
const view = computed<'board' | 'list' | 'timeline' | 'calendar' | 'insights'>({
  get: () => (['list', 'timeline', 'calendar', 'insights'].includes(route.query.view as string) ? (route.query.view as any) : 'board'),
  set: (v) => router.replace({ query: { ...route.query, view: v === 'board' ? undefined : v } }),
})

const taskId = computed(() => (route.query.task as string) || null)
function openTask(tk: Task | string, ev?: MouseEvent) {
  const id = typeof tk === 'string' ? tk : tk.id
  focusedId.value = id
  if (ev && (ev.ctrlKey || ev.metaKey || ev.shiftKey) && (canWrite.value || canValidate.value)) {
    selection.toggle(id, ev.shiftKey)
    return
  }
  // Clic sur la tâche déjà ouverte : elle se referme.
  if (taskId.value === id) return closeTask()
  router.push({ query: { ...route.query, task: id } })
}
function closeTask() {
  const { task: _t, ...rest } = route.query
  router.push({ query: rest })
}

const visible = computed(() => filters.filtered.value)
const order = computed(() => (visible.value?.columns ?? []).flatMap((c) => c.tasks.map((x) => x.id)))
const totalCount = computed(() => allTasks(board.value).filter((x) => filters.showSubtasks.value || hasOwnCard(x)).length)

// --- Sélection multiple et actions en lot ---
const selection = useBoardSelection(order)
const selectedTasks = computed(() => {
  if (!selection.count.value || !board.value) return []
  return allTasks(board.value).filter((tk) => selection.has(tk.id))
})
const bulkBusy = ref(false)
watch([boardId, view], () => selection.clear())

async function runBulk(fn: (tasks: Task[]) => Promise<void>, messageKey: string) {
  const list = selectedTasks.value
  if (!list.length || bulkBusy.value) return
  bulkBusy.value = true
  try {
    await fn(list)
    toast.success(t(messageKey, { count: list.length }))
    selection.clear()
  } finally {
    bulkBusy.value = false
  }
}
async function bulkMove(colId: string) {
  const dest = board.value?.columns.find((c) => c.id === colId)
  if (!dest) return
  let lastPos = dest.tasks.reduce<number | undefined>((m, x) => (m == null || x.position > m ? x.position : m), undefined)
  await runBulk(async (list) => {
    for (const tk of list) {
      if (tk.column_id === colId) continue
      const pos = positionBetween(lastPos, undefined)
      lastPos = pos
      await actions.moveTask(tk.id, colId, pos)
    }
  }, 'bulk.done')
}
const bulkPriority = (p: Priority) => runBulk(async (list) => {
  for (const tk of list) if (tk.priority !== p) await actions.updateTask(tk.id, { priority: p })
}, 'bulk.done')
const bulkAssign = (uid: string) => runBulk(async (list) => {
  for (const tk of list) if (!tk.assignees.includes(uid)) await actions.setAssignee(tk.id, uid, true)
}, 'bulk.done')
const bulkLabel = (lid: string) => {
  const lbl = board.value?.labels.find((l) => l.id === lid)
  if (!lbl) return
  return runBulk(async (list) => {
    for (const tk of list) if (!tk.labels.some((l) => l.id === lid)) await actions.setLabel(tk.id, lbl, true)
  }, 'bulk.done')
}
async function bulkComplete(done: boolean) {
  const list = selectedTasks.value.filter((tk) => tk.is_completed !== done)
  if (!list.length) return
  if (done && board.value) {
    const byId = indexTasks(allTasks(board.value))
    const blockers = list.flatMap((tk) => openBlockers(tk, byId, board.value!.id))
    const unique = [...new Map(blockers.map((b) => [b.id, b])).values()]
    if (unique.length && !(await confirmBlocked(unique))) return
  }
  await runBulk(async () => {
    for (const tk of list) await actions.toggleDone(tk.id, user.value?.id)
  }, 'bulk.done')
}
async function bulkDelete() {
  const list = selectedTasks.value
  if (!list.length) return
  if (!(await confirmDialog({
    title: t('bulk.deleteTitle', { count: list.length }),
    message: t('bulk.deleteMessage'),
    confirmLabel: t('common.delete'),
    danger: true,
  }))) return
  await runBulk(async () => {
    for (const tk of list) await actions.deleteTask(tk, false)
  }, 'bulk.deleted')
}

// --- Renommage du tableau ---
const renaming = ref(false)
const nameDraft = ref('')
function startRename() {
  if (!canWrite.value || !board.value) return
  nameDraft.value = board.value.name
  renaming.value = true
  nextTick(() => (document.querySelector('.board-title-input') as HTMLInputElement | null)?.select())
}
async function commitRename() {
  renaming.value = false
  if (board.value && nameDraft.value.trim() && nameDraft.value.trim() !== board.value.name) {
    await renameBoard(board.value.id, nameDraft.value.trim())
  }
}

const settingsOpen = ref(route.query.gh === 'settings')
const emailExtOn = computed(() => !!board.value?.extensions?.includes('email'))
const { data: boardMail } = useBoardMail(boardId, emailExtOn)
const { data: myIntake } = useMyIntake()
function copyMailAddress() {
  navigator.clipboard.writeText(boardMail.value!.address)
  if (!myIntake.value?.enabled || myIntake.value.emails.some((e) => e.verified)) return toast.success(t('mailIntake.addressCopied'))
  toast(t('mailIntake.copiedNotKnown'), { duration: 10_000, action: { label: t('mailIntake.confirmMine'), run: () => navigateTo(links.settings(wsId.value, 'mail-tasks')) } })
}
const settingsTab = ref<'extensions' | undefined>(settingsOpen.value ? 'extensions' : undefined)
const settingsExt = ref<BoardExtension['key'] | null>(route.query.gh === 'settings' ? 'github' : null)
function openSettings(tab?: 'extensions', ext?: BoardExtension['key']) {
  settingsTab.value = tab
  settingsExt.value = ext ?? null
  settingsOpen.value = true
}
const boardMenuOpen = ref(false)
const boardMenu = computed<MenuItem[]>(() => [
  { label: t('common.copyLink'), icon: Link2, onSelect: () => { navigator.clipboard.writeText(location.href.split('?')[0]!); toast.success(t('common.linkCopied')) } },
  ...(emailExtOn.value && boardMail.value?.enabled && allows('boards', 'edit') ? [{ label: t('mailIntake.copyAddress'), icon: Mail, onSelect: copyMailAddress }] : []),
  ...openInAppItems(links.board(wsId.value, boardId.value)),
  { label: t('board.exportCsv'), icon: FileSpreadsheet, onSelect: () => { window.location.href = `/api/boards/${boardId.value}/export.csv?lang=${locale.value}` } },
  ...(canManage.value ? [
    { label: t('common.rename'), icon: Pencil, onSelect: startRename },
    { label: t('extensions.title'), icon: Puzzle, onSelect: () => openSettings('extensions') },
    { label: t('board.settings'), icon: Settings2, onSelect: () => openSettings() },
  ] : []),
  ...(isAdmin.value && board.value ? [{ divider: true }, { label: t('common.delete'), icon: Trash2, danger: true, onSelect: () => deleteBoard(board.value!) }] : []),
])

// --- Actions des vues ---
async function onToggle(tk: Task, ev?: MouseEvent) {
  if (ev?.currentTarget) motion.pulse(ev.currentTarget as Element)
  await actions.toggleDone(tk.id, user.value?.id)
}
/** Les filtres actifs pré-remplissent la nouvelle tâche (comme Linear). */
function filterDefaults() {
  return {
    assignees: filters.assignees.value.filter((a) => a !== 'none'),
    labels: filters.labels.value,
    priority: (filters.priorities.value.length === 1 ? Number(filters.priorities.value[0]) : 0) as Priority,
  }
}
async function onCreate(columnId: string, titles: string[], atTop: boolean, issue: number | null) {
  await actions.addTasks(columnId, titles, { at_top: atTop, ...filterDefaults() }, issue)
}
/** Ajout rapide d'une colonne → formulaire complet, colonne et titre repris. */
function onExpand(columnId: string, title: string, atTop: boolean, issue: number | null) {
  openCreateTask({ boardId: boardId.value, columnId, title, atTop, issue, full: true, ...filterDefaults() })
}
async function onSetDone(columnId: string) {
  const cur = board.value?.automations ?? {}
  await actions.saveAutomations({ ...cur, on_complete_move_to: cur.on_complete_move_to === columnId ? null : columnId, auto_validate_on_move: cur.auto_validate_on_move ?? true })
}
async function onReschedule(tk: Task, start: string | null, due: string) {
  await actions.updateTask(tk.id, { start_date: start, due_date: due })
}

// --- Menu contextuel & sélecteurs rapides ---
const ctxTask = ref<Task | null>(null)
const ctxPos = ref<{ x: number; y: number } | null>(null)
const ctxOpen = ref(false)
const picker = ref<'status' | 'priority' | 'assignee' | 'label' | 'due' | 'parent' | null>(null)
const pickerOpen = computed({ get: () => !!picker.value, set: (v) => { if (!v) picker.value = null } })

function openMenu(tk: Task, ev: MouseEvent) {
  ctxTask.value = tk
  ctxPos.value = { x: ev.clientX, y: ev.clientY }
  ctxOpen.value = true
}
function openPicker(kind: NonNullable<typeof picker.value>, tk: Task, pos?: { x: number; y: number }) {
  ctxTask.value = tk
  if (pos) ctxPos.value = pos
  nextTick(() => (picker.value = kind))
}
const ctxItems = computed<MenuItem[]>(() => {
  const tk = ctxTask.value
  if (!tk) return []
  return [
    { label: t('common.open'), icon: ExternalLink, shortcut: 'enter', onSelect: () => openTask(tk) },
    ...openAside(links.task(wsId.value, boardId.value, tk.id)),
    ...(canValidate.value ? [{ label: tk.is_completed ? t('task.reopen') : t('task.markDone'), icon: CircleCheck, shortcut: 'x', onSelect: () => onToggle(tk) }] : []),
    ...(canWrite.value ? [
      { divider: true },
      { label: t('task.changeStatus'), icon: ArrowRightLeft, shortcut: 's', onSelect: () => openPicker('status', tk) },
      { label: t('task.setPriority'), icon: Signal, shortcut: 'p', onSelect: () => openPicker('priority', tk) },
      { label: t('task.assignTo'), icon: UserRound, shortcut: 'a', onSelect: () => openPicker('assignee', tk) },
      { label: t('task.addLabels'), icon: Tag, shortcut: 'l', onSelect: () => openPicker('label', tk) },
      { label: t('task.dueDate'), icon: CalendarDays, shortcut: 'd', onSelect: () => openPicker('due', tk) },
      { label: t('task.changeParent'), icon: ListTree, onSelect: () => openPicker('parent', tk) },
    ] : []),
    { divider: true },
    { label: t('common.copyLink'), icon: Link2, onSelect: () => { navigator.clipboard.writeText(location.origin + links.task(wsId.value, boardId.value, tk.id)); toast.success(t('common.linkCopied')) } },
    ...(canWrite.value ? [{ label: t('common.delete'), icon: Trash2, danger: true, shortcut: 'delete', onSelect: () => actions.deleteTask(tk) }] : []),
  ]
})
const ctxLive = computed(() => (ctxTask.value ? allTasks(board.value).find((x) => x.id === ctxTask.value!.id) ?? ctxTask.value : null))
const pStatus = computed({ get: () => ctxLive.value?.column_id ?? '', set: (cid: string) => {
  if (!ctxLive.value) return
  const col = board.value?.columns.find((c) => c.id === cid)
  actions.moveTask(ctxLive.value.id, cid, positionBetween(col?.tasks.at(-1)?.position, undefined))
} })
const pPriority = computed({ get: () => (ctxLive.value?.priority ?? 0) as Priority, set: (p: Priority) => ctxLive.value && actions.updateTask(ctxLive.value.id, { priority: p }) })
const pAssignees = computed({ get: () => ctxLive.value?.assignees ?? [], set: (v: string[]) => ctxLive.value && actions.setAssignees(ctxLive.value.id, v) })
const pLabels = computed({ get: () => ctxLive.value?.labels.map((l) => l.id) ?? [], set: (v: string[]) => ctxLive.value && board.value && actions.setLabels(ctxLive.value.id, v, board.value.labels) })
const pDue = computed({ get: () => ctxLive.value?.due_date ?? null, set: (d: string | null | undefined) => ctxLive.value && actions.updateTask(ctxLive.value.id, { due_date: d ?? null }) })
const pParent = computed({ get: () => ctxLive.value?.parent_id ?? '', set: (id: string) => ctxLive.value && id !== (ctxLive.value.parent_id ?? '') && actions.setParent(ctxLive.value.id, id || null) })
async function pCreateLabel(name: string, color: string) {
  const l = await actions.createLabel(name, color)
  if (ctxLive.value) await actions.setLabel(ctxLive.value.id, l, true)
}

// --- Navigation clavier (J/K/H/L façon Linear / kan.bn) ---
const focusedId = ref<string | null>(null)
function focusedPos() {
  const cols = visible.value?.columns ?? []
  for (let c = 0; c < cols.length; c++) {
    const i = cols[c]!.tasks.findIndex((x) => x.id === focusedId.value)
    if (i !== -1) return { c, i }
  }
  return null
}
function setFocus(id: string | undefined) {
  if (!id) return
  focusedId.value = id
  nextTick(() => document.querySelector(`[data-task-id="${id}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'smooth' }))
}
function moveFocus(dc: number, di: number) {
  const cols = visible.value?.columns ?? []
  const p = focusedPos()
  if (!p) return setFocus(cols.find((c) => c.tasks.length)?.tasks[0]?.id)
  if (view.value === 'list' && dc === 0) return setFocus(order.value[order.value.indexOf(focusedId.value!) + di])
  if (dc) {
    let c = p.c + dc
    while (cols[c] && !cols[c]!.tasks.length) c += dc
    const col = cols[c]
    if (col) setFocus(col.tasks[Math.min(p.i, col.tasks.length - 1)]?.id)
  } else {
    const col = cols[p.c]!
    setFocus(col.tasks[Math.max(0, Math.min(col.tasks.length - 1, p.i + di))]?.id)
  }
}
function focusedTask() { return allTasks(board.value).find((x) => x.id === focusedId.value) }
function pickerAtFocus(kind: NonNullable<typeof picker.value>) {
  const tk = focusedTask()
  if (!tk || !canWrite.value) return
  const r = document.querySelector(`[data-task-id="${tk.id}"]`)?.getBoundingClientRect()
  openPicker(kind, tk, r ? { x: r.left + 12, y: r.bottom } : undefined)
}
async function shiftColumn(dir: number) {
  const tk = focusedTask()
  const cols = board.value?.columns ?? []
  const ci = cols.findIndex((c) => c.id === tk?.column_id)
  const dest = cols[ci + dir]
  if (!tk || !dest || !canWrite.value) return
  await actions.moveTask(tk.id, dest.id, positionBetween(undefined, dest.tasks[0]?.position))
  setFocus(tk.id)
}
const toolbar = ref<{ openSearch: () => void; openFilters: () => void } | null>(null)
const panelOpen = computed(() => !!taskId.value)
const when = (fn: () => void) => () => {
  if (panelOpen.value || view.value === 'timeline' || view.value === 'calendar' || view.value === 'insights') return false
  fn()
}
useShortcuts([
  { keys: 'j', handler: when(() => moveFocus(0, 1)) },
  { keys: 'k', handler: when(() => moveFocus(0, -1)) },
  { keys: 'arrowdown', handler: when(() => moveFocus(0, 1)) },
  { keys: 'arrowup', handler: when(() => moveFocus(0, -1)) },
  { keys: 'h', handler: when(() => moveFocus(-1, 0)) },
  { keys: 'l', handler: when(() => moveFocus(1, 0)) },
  { keys: 'arrowleft', handler: when(() => moveFocus(-1, 0)) },
  { keys: 'arrowright', handler: when(() => moveFocus(1, 0)) },
  { keys: 'shift+arrowleft', handler: when(() => shiftColumn(-1)) },
  { keys: 'shift+arrowright', handler: when(() => shiftColumn(1)) },
  { keys: 'enter', handler: when(() => focusedId.value && openTask(focusedId.value)) },
  { keys: 'x', handler: when(() => { const tk = focusedTask(); if (tk && canValidate.value) onToggle(tk) }) },
  { keys: 'p', handler: when(() => pickerAtFocus('priority')) },
  { keys: 'a', handler: when(() => pickerAtFocus('assignee')) },
  { keys: 's', handler: when(() => pickerAtFocus('status')) },
  { keys: 'd', handler: when(() => pickerAtFocus('due')) },
  { keys: 'shift+l', handler: when(() => pickerAtFocus('label')) },
  { keys: 'delete', handler: when(() => { const tk = focusedTask(); if (tk && canWrite.value) actions.deleteTask(tk) }) },
  { keys: 'backspace', handler: when(() => { const tk = focusedTask(); if (tk && canWrite.value) actions.deleteTask(tk) }) },
  { keys: 'f', handler: () => toolbar.value?.openSearch() },
  { keys: 'shift+f', handler: () => toolbar.value?.openFilters() },
  { keys: '1', handler: () => (view.value = 'board') },
  { keys: '2', handler: () => (view.value = 'list') },
  { keys: '3', handler: () => (view.value = 'timeline') },
  { keys: 'escape', handler: () => { if (selection.count.value) selection.clear() } },
  { keys: '4', handler: () => (view.value = 'calendar') },
  { keys: '5', handler: () => (view.value = 'insights') },
])

// --- Actions contextuelles dans la palette de commandes ---
function toggleOriginFilter(o: OriginFilter) {
  const cur = filters.origins.value
  filters.origins.value = cur.includes(o) ? cur.filter((x) => x !== o) : [...cur, o]
}
async function syncGithubNow() {
  if (!board.value) return
  await api(`/api/boards/${board.value.id}/github/sync`, { method: 'POST' })
  toast.success(t('github.synced'))
  qc.invalidateQueries({ queryKey: boardKey(board.value.id) })
}
usePageCommands(() => {
  const b = board.value
  if (!b) return []
  const group = t('command.groups.board')
  const cmds: PageCommand[] = [
    { id: 'board-copy-link', group, label: t('common.copyLink'), icon: Link2, keywords: 'link lien url copier copy', run: () => { navigator.clipboard.writeText(location.href.split('?')[0]!); toast.success(t('common.linkCopied')) } },
    { id: 'board-export-csv', group, label: t('board.exportCsv'), icon: FileSpreadsheet, keywords: 'export csv tableur', run: () => { window.location.href = `/api/boards/${boardId.value}/export.csv?lang=${locale.value}` } },
  ]
  if (canManage.value) {
    cmds.push(
      { id: 'board-rename', group, label: t('common.rename'), icon: Pencil, keywords: 'renommer rename', run: startRename },
      { id: 'board-ext', group, label: t('extensions.title'), icon: Puzzle, keywords: 'extensions github mail webhook workflow flux limites dormantes stale', run: () => openSettings('extensions') },
      { id: 'board-settings', group, label: t('board.settings'), icon: Settings2, keywords: 'parametres settings board tableau', run: () => openSettings() },
    )
  }
  if (emailExtOn.value && boardMail.value?.enabled && allows('boards', 'edit')) {
    cmds.push({ id: 'board-copy-mail', group, label: t('mailIntake.copyAddress'), icon: Mail, keywords: 'email mail adresse copy copier', run: copyMailAddress })
  }
  if (b.github?.length && canManage.value && isAdmin.value) {
    cmds.push({ id: 'board-gh-sync', group, label: t('github.sync'), icon: RefreshCw, keywords: 'github sync synchroniser issues', run: syncGithubNow })
  }
  if (isWorkflowActive(b) && (b.stale_days ?? 0) > 0) {
    cmds.push({
      id: 'board-filter-stale',
      group,
      label: t('command.boardFilterStale'),
      icon: Clock,
      keywords: 'filtre filter dormantes stale workflow flux',
      run: () => { filters.stale.value = !filters.stale.value },
    })
  }
  for (const [o, icon] of [['github', Github], ['mail', Mail], ['webhook', Webhook]] as [OriginFilter, typeof Github][]) {
    cmds.push({
      id: `board-origin-${o}`,
      group,
      label: t('command.boardFilterOrigin', { origin: t(`filters.originValues.${o}`) }),
      icon,
      keywords: `filtre filter origine origin ${o}`,
      run: () => toggleOriginFilter(o),
    })
  }
  return cmds
})

// Tableau introuvable / inaccessible
watch(error, (e: any) => { if (e) toast.error(t('board.notFound')) })

const root = ref<HTMLElement | null>(null)
watch([board, view], async ([b], [old]) => {
  if (!b || (old && old.id === b.id && view.value === 'board' && root.value?.dataset.animated === view.value)) return
  await nextTick()
  if (root.value) {
    root.value.dataset.animated = view.value
    motion.stagger(root.value.querySelectorAll('.col, .lv-group, .tl-row'), { y: 8, each: 0.03 })
  }
}, { immediate: true })

useHead({ title: () => board.value?.name ?? t('nav.boards') })
</script>

<template>
  <div class="page">
    <AppPageHeader :crumbs="[{ label: t('nav.boards'), icon: Kanban }]">
      <template #title>
        <input v-if="renaming" v-model="nameDraft" class="board-title-input" @keydown.enter="commitRename" @keydown.esc="renaming = false" @blur="commitRename" />
        <h1 v-else-if="board" class="board-title" @dblclick="startRename">{{ board.name }}</h1>
      </template>
      <span class="members">
        <UiAvatar v-for="m in (members.data.value ?? []).slice(0, 5)" :key="m.user_id" :name="m.name" :src="m.avatar_url" :size="20" ring />
      </span>
      <UiSegmented
        v-model="view"
        class="views"
        :options="[{ value: 'board', icon: Columns3, label: t('board.views.board'), title: t('board.views.board') }, { value: 'list', icon: List, label: t('board.views.list'), title: t('board.views.list') }, { value: 'timeline', icon: GanttChart, label: t('board.views.timeline'), title: t('board.views.timeline') }, { value: 'calendar', icon: CalendarRange, label: t('planning.boardCalendar'), title: t('planning.boardCalendar') }, { value: 'insights', icon: ChartColumn, label: t('boardInsights.title'), title: t('boardInsights.title') }]"
      />
      <UiMenu v-model:open="boardMenuOpen" :items="boardMenu" placement="bottom-end">
        <UiButton size="sm" variant="ghost" :icon="MoreHorizontal" :aria-label="t('common.more')" />
      </UiMenu>
      <AppEditToggle area="boards" />
      <UiButton v-if="canWrite" size="sm" variant="primary" :icon="Plus" class="new-btn" @click="openCreateTask({ boardId })">{{ t('task.new') }}</UiButton>
    </AppPageHeader>

    <div v-if="isLoading" class="loading">
      <div v-for="i in 4" :key="i" class="skel-col"><div class="skeleton" style="height: 20px; width: 50%" /><div v-for="j in 3" :key="j" class="skeleton" style="height: 74px" /></div>
    </div>
    <UiEmpty v-else-if="!board" :icon="SearchX" :title="t('board.notFound')" :description="t('board.notFoundHint')">
      <UiButton :to="links.home(wsId)">{{ t('common.backHome') }}</UiButton>
    </UiEmpty>
    <template v-else>
      <BoardToolbar ref="toolbar" :board="board" :filters="filters" :total="totalCount" :shown="order.length" />
      <BoardGithubAlert v-if="board.github" :links="board.github" :can-fix="canManage && isAdmin" @settings="openSettings('extensions', 'github')" />
      <BoardGithubInvite v-if="board.github && canValidate" />
      <div ref="root" class="board-area">
        <BoardKanban
          v-if="view === 'board'"
          :board="visible!"
          :full-board="board"
          :can-write="canWrite"
          :can-manage="canManage"
          :can-validate="canValidate"
          :focused-id="focusedId"
          :selected-ids="selection.selected.value"
          :sorted="filters.sort.value !== 'manual'"
          @open="openTask"
          @toggle="onToggle"
          @menu="openMenu"
          @move="(id, col, pos) => actions.moveTask(id, col, pos)"
          @move-column="(id, pos) => actions.moveColumn(id, pos)"
          @create="onCreate"
          @expand="onExpand"
          @create-column="(name) => actions.createColumn(name)"
          @rename-column="(id, name) => actions.renameColumn(id, name)"
          @delete-column="(c) => actions.deleteColumn(c)"
          @set-done-column="onSetDone"
          @open-workflow="openSettings('extensions', 'workflow')"
        />
        <BoardListView
          v-else-if="view === 'list'"
          :board="visible!"
          :full-board="board"
          :can-write="canWrite"
          :can-validate="canValidate"
          :focused-id="focusedId"
          :selected-ids="selection.selected.value"
          @open="openTask"
          @toggle="onToggle"
          @menu="openMenu"
          @create="onCreate"
          @expand="onExpand"
        />
        <BoardCalendarView v-else-if="view === 'calendar'" :board="visible!" :full-board="board" @open="openTask" />
        <BoardInsights v-else-if="view === 'insights'" :board="board" :tasks="filters.counted.value" :filtered="filters.narrowed.value" @open="openTask" />
        <BoardTimeline v-else :board="visible!" :full-board="board" :can-write="canWrite" @open="openTask" @reschedule="onReschedule" />

        <Transition :css="false" @enter="motion.panelRight.onEnter" @leave="motion.panelRight.onLeave">
          <TaskPanel v-if="taskId" :key="'panel'" :board="board" :task-id="taskId" :order="order" :can-write="canWrite" :can-validate="canValidate" @close="closeTask" @navigate="(id) => router.replace({ query: { ...route.query, task: id } })" />
        </Transition>
        <BoardBulkBar
          v-if="selectedTasks.length"
          :board="board"
          :tasks="selectedTasks"
          :can-write="canWrite"
          :can-validate="canValidate"
          :busy="bulkBusy"
          @clear="selection.clear()"
          @move="bulkMove"
          @priority="bulkPriority"
          @assign="bulkAssign"
          @label="bulkLabel"
          @complete="bulkComplete"
          @delete="bulkDelete"
        />
      </div>

      <UiMenu v-model:open="ctxOpen" :items="ctxItems" :virtual-rect="ctxPos" :width="230" />
      <template v-if="ctxLive">
        <TaskStatusPicker v-if="picker === 'status'" v-model="pStatus" v-model:open="pickerOpen" :board="board" :virtual-rect="ctxPos" />
        <TaskPriorityPicker v-if="picker === 'priority'" v-model="pPriority" v-model:open="pickerOpen" :virtual-rect="ctxPos" />
        <TaskAssigneePicker v-if="picker === 'assignee'" v-model="pAssignees" v-model:open="pickerOpen" :virtual-rect="ctxPos" />
        <TaskLabelPicker v-if="picker === 'label'" v-model="pLabels" v-model:open="pickerOpen" :labels="board.labels" :github="board.github?.find((g) => g.repo === ctxLive?.github?.repo)" :can-create="canWrite" :virtual-rect="ctxPos" @create="pCreateLabel" />
        <TaskDatePicker v-if="picker === 'due'" v-model="pDue" v-model:open="pickerOpen" :virtual-rect="ctxPos" />
        <TaskParentPicker v-if="picker === 'parent' && ctxLive" v-model="pParent" v-model:open="pickerOpen" :board="board" :task="ctxLive" :virtual-rect="ctxPos" />
      </template>
      <BoardSettingsDialog v-if="canManage" v-model:open="settingsOpen" :board="board" :initial-tab="settingsTab" :initial-extension="settingsExt" />
    </template>
  </div>
</template>

<style scoped>
.board-title { margin: 0; font-size: 15px; font-weight: 600; padding: 0 6px; cursor: text; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.board-title-input { font-weight: 600; height: 26px; padding: 0 6px; border: 1px solid var(--border-focus); border-radius: var(--r-sm); background: var(--bg-input); outline: none; }
.members { display: flex; margin-right: 8px; }
.members > * + * { margin-left: -5px; }
.board-area { position: relative; flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.loading { display: flex; gap: 12px; padding: 16px; }
.skel-col { width: 300px; display: flex; flex-direction: column; gap: 8px; }
@media (max-width: 639px) {
  .members, .new-btn { display: none; }
}
</style>
