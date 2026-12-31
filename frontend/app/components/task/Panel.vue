<script setup lang="ts">
import { useAppHandoff } from '~/composables/useAppHandoff'
import { X, ChevronUp, ChevronDown, ChevronRight, Link2, MoreHorizontal, Trash2, CalendarDays, CalendarClock, UserRound, Tag, Users, Kanban, CornerLeftUp, Copy, LockKeyhole, ListTree, Hourglass, CircleCheck, Plus } from 'lucide-vue-next'
import { useDebounceFn, onClickOutside } from '@vueuse/core'
import { useQuery } from '@tanstack/vue-query'
import { CalendarSync, CalendarRange, CircleDot, ExternalLink, GitBranch, Repeat, Webhook } from 'lucide-vue-next'
import type { CalEvent, EventDetail } from '~/composables/useCalendar'
import { isTimed, timeOf } from '~/utils/dates'
import { api, errorMessage } from '~/composables/api'
import type { Board, Task, TaskRef, Priority, TaskRepeat, TaskReminder } from '~/types'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { useBoardActions, columnProgress, allTasks } from '~/composables/useBoard'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'
import { useLayer } from '~/composables/useLayer'
import { useShortcuts } from '~/composables/useShortcuts'
import { useBreakpoint } from '~/composables/useBreakpoint'
import { motion } from '~/composables/useMotion'
import { toast } from '~/composables/useToast'
import { awaitedOn, validatedBy } from '~/utils/taskState'
import { ancestors, childrenOf } from '~/utils/taskTree'
import { blockedBy, blockersOf, datesConflict, indexTasks } from '~/utils/taskLinks'
import { branchName } from '~/utils/githubIssue'
import { useGroups } from '~/composables/useGroups'
import { usePersonal } from '~/composables/usePersonalItems'
import { columnAgeDays, taskStaleDays } from '~/utils/workflow'

const props = defineProps<{ board: Board; taskId: string; order: string[]; canWrite: boolean; canValidate?: boolean }>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'navigate', id: string): void }>()

// Clic à côté du panneau : il se ferme. Sauf sur une autre tâche (le panneau passe à
// celle-ci) et dans les menus, sélecteurs et fenêtres ouverts depuis le panneau.
const panelEl = ref<HTMLElement | null>(null)
// Page gardée en mémoire (autre onglet) : un clic sur la page affichée ne concerne pas ce panneau. Le fermer
// changerait l’adresse de l’autre page (fichier LaTeX ouvert perdu).
let shown = true
onActivated(() => { shown = true })
onDeactivated(() => { shown = false })
onClickOutside(panelEl, () => { if (shown) emit('close') }, {
  ignore: ['[data-task-id]', '[data-subtask-id]', '.tl-name', '.tl-bar', '.popover', '.menu', '.combo', '[role="dialog"]', '.dialog-overlay', '.toast', '.toaster', '.android-banner'],
})

const { wsId, member, boards } = useWorkspace()
const { user } = useAuth()
const { t, formatDate, relativeTime } = useI18n()
const { openInAppItems } = useAppHandoff()
const openAside = useOpenAside(wsId)
const { isMobile } = useBreakpoint()
const boardId = computed(() => props.board.id)
const actions = useBoardActions(boardId)

const task = computed<Task | undefined>(() => allTasks(props.board).find((x) => x.id === props.taskId))
const parents = computed(() => ancestors(task.value, allTasks(props.board)))
const parent = computed(() => parents.value.at(-1))
const children = computed(() => childrenOf(allTasks(props.board)))
const subtasks = computed(() => children.value.get(props.taskId) ?? [])
const column = computed(() => props.board.columns.find((c) => c.id === task.value?.column_id))
const colAge = computed(() => (task.value ? columnAgeDays(task.value, props.board) : null))
const isStale = computed(() => (task.value ? taskStaleDays(task.value, props.board) !== null : false))
const colAgeLabel = computed(() => {
  if (colAge.value === null) return ''
  if (colAge.value === 0) return t('workflow.inColumnToday')
  if (colAge.value === 1) return t('workflow.inColumnYesterday')
  return t('workflow.inColumnDays', { days: colAge.value })
})

const canWriteText = computed(() => props.canWrite && !task.value?.github)

const open = ref(true)
function close() { emit('close') }
useLayer(open, close, { modal: isMobile.value })

// --- Titre ---
const title = ref('')
const titleEl = ref<HTMLTextAreaElement | null>(null)
watch(() => task.value?.title, (v) => { if (v !== undefined && document.activeElement !== titleEl.value) title.value = v; nextTick(autosize) }, { immediate: true })
function autosize() {
  if (!titleEl.value) return
  titleEl.value.style.height = 'auto'
  titleEl.value.style.height = `${titleEl.value.scrollHeight}px`
}
async function saveTitle() {
  const v = title.value.trim()
  if (!task.value || !v || v === task.value.title) { title.value = task.value?.title ?? ''; return }
  await actions.updateTask(task.value.id, { title: v })
}

// --- Description (sauvegarde automatique) ---
const description = ref('')
const descFocused = ref(false)
watch(() => [props.taskId, task.value?.description] as const, ([, d]) => { if (!descFocused.value) description.value = d ?? '' }, { immediate: true })
async function saveDescription() {
  if (!task.value) return
  const v = description.value || null
  if (v === (task.value.description ?? null)) return
  await actions.updateTask(task.value.id, { description: v })
}
const saveDesc = useDebounceFn(saveDescription, 900)
watch(description, () => { if (descFocused.value) saveDesc() })

// --- Propriétés ---
const columnModel = computed({
  get: () => task.value?.column_id ?? '',
  set: (cid: string) => {
    if (!task.value || cid === task.value.column_id) return
    const dest = props.board.columns.find((c) => c.id === cid)
    const max = dest?.tasks.reduce((m, x) => Math.max(m, x.position), 0) ?? 0
    actions.moveTask(task.value.id, cid, max + 65536)
  },
})
const priorityModel = computed({
  get: () => (task.value?.priority ?? 0) as Priority,
  set: (p: Priority) => task.value && actions.updateTask(task.value.id, { priority: p }),
})
const assigneeModel = computed({
  get: () => task.value?.assignees ?? [],
  set: (ids: string[]) => task.value && actions.setAssignees(task.value.id, ids),
})
const groupsModel = computed({
  get: () => task.value?.groups ?? [],
  set: (ids: string[] | undefined) => { if (task.value) actions.setGroups(task.value.id, ids ?? []).catch((e) => toast.error(errorMessage(e))) },
})
const { data: allGroups } = useGroups(wsId)
const linkedGroups = computed(() => (task.value?.groups ?? []).map((id) => allGroups.value?.find((g) => g.id === id)).filter((g) => !!g))
const labelModel = computed({
  get: () => task.value?.labels.map((l) => l.id) ?? [],
  set: (ids: string[]) => task.value && actions.setLabels(task.value.id, ids, props.board.labels),
})
const dueModel = computed({
  get: () => task.value?.due_date ?? null,
  set: (d: string | null | undefined) => task.value && actions.updateTask(task.value.id, { due_date: d ?? null }),
})
// Événement lié (créneau) : l'échéance prend le début de l'occurrence choisie.
const eventOpen = ref(false)
const { data: linkedEvent } = useQuery({
  queryKey: computed(() => ['ws', wsId.value, 'event', task.value?.event_id]),
  queryFn: () => api<EventDetail>(`/api/workspaces/${wsId.value}/events/${task.value!.event_id}`, { silent: true }),
  enabled: computed(() => !!task.value?.event_id),
})
function linkEvent(e: CalEvent | null) {
  if (!task.value) return
  if (!e) actions.updateTask(task.value.id, { event_id: null, event_start: null })
  else actions.updateTask(task.value.id, { event_id: e.event_id!, event_start: e.starts_at, due_date: e.starts_at })
}
const REPEATS: TaskRepeat[] = ['daily', 'weekly', 'biweekly', 'monthly', 'yearly']
const repeatOpen = ref(false)
const repeatItems = computed(() => [{ value: '', label: t('taskRepeat.none') }, ...REPEATS.map((r) => ({ value: r, label: t(`taskRepeat.${r}`) }))])
function setReminders(r: TaskReminder[] | null) {
  if (!task.value) return
  if (r?.length && !task.value.due_date) { toast.error(t('taskReminder.needsDate')); return }
  actions.updateTask(task.value.id, { reminders: r })
}
function setRepeat(v: string) {
  if (!task.value) return
  if (v && !task.value.due_date && !task.value.start_date) { toast.error(t('taskRepeat.needsDate')); return }
  actions.updateTask(task.value.id, { repeat: (v || null) as TaskRepeat | null })
}
const dueLabel = (d: string) => (isTimed(d) ? `${formatDate(d)} · ${timeOf(d)}` : formatDate(d))
const startModel = computed({
  get: () => task.value?.start_date ?? null,
  set: (d: string | null | undefined) => task.value && actions.updateTask(task.value.id, { start_date: d ?? null }),
})
async function createLabel(name: string, color: string) {
  if (!task.value) return
  const l = await actions.createLabel(name, color)
  await actions.setLabel(task.value.id, l, true)
}
function setPerPerson(v: boolean) { if (task.value) actions.updateTask(task.value.id, { is_per_person: v }) }
function setRequireAll(v: boolean) { if (task.value) actions.updateTask(task.value.id, { require_all_validations: v }) }

const myWontDo = computed(() => !!task.value?.is_per_person && !!user.value && !!task.value.wont_do?.includes(user.value.id))
const myValidated = computed(() => !!task.value && validatedBy(task.value, user.value?.id))
/** Parente validée pour moi : qui est encore attendu sur ses sous-tâches. */
const awaited = computed(() => (task.value && !task.value.is_per_person && !task.value.is_completed && myValidated.value ? awaitedOn(subtasks.value).map((id) => member(id)?.name ?? '?').join(', ') : ''))
const allWontDo = computed(() => !!task.value?.is_per_person && !!task.value.assignees.length && task.value.assignees.every((a) => task.value!.wont_do?.includes(a)))
const checkEl = ref<HTMLElement | null>(null)
function toggleDone() {
  if (!task.value || !(props.canValidate ?? props.canWrite)) return
  motion.pulse(checkEl.value)
  actions.toggleDone(task.value.id, user.value?.id)
}

// --- Calendriers CalDAV où la tâche est synchronisée (pour moi) ---
const { data: calLinks } = useQuery({
  queryKey: computed(() => ['task-caldav', props.taskId]),
  queryFn: () => api<{ account_id: string; name: string; color?: string | null; last_synced_at: string; remote_deleted: boolean }[]>(`/api/boards/tasks/${props.taskId}/caldav`, { silent: true }),
  staleTime: 15_000,
})
const assignedToMe = computed(() => !!user.value && !!task.value?.assignees.includes(user.value.id))

// --- Navigation ---
const idx = computed(() => props.order.indexOf(props.taskId))
const prevId = computed(() => (idx.value > 0 ? props.order[idx.value - 1] : null))
const nextId = computed(() => (idx.value >= 0 && idx.value < props.order.length - 1 ? props.order[idx.value + 1] : null))
useShortcuts([
  { keys: 'k', handler: () => prevId.value && emit('navigate', prevId.value) },
  { keys: 'j', handler: () => nextId.value && emit('navigate', nextId.value) },
  { keys: 'x', handler: toggleDone },
  { keys: 'b', handler: () => (task.value?.github ? copyBranch() : false) },
  { keys: 'mod+.', global: true, handler: copyLink },
])

const link = computed(() => `${location.origin}${links.task(wsId.value, props.board.id, props.taskId)}`)
function copyLink() {
  navigator.clipboard.writeText(link.value)
  toast.success(t('common.linkCopied'))
}
// --- Déplacer vers un autre tableau (en bas de sa première colonne, étiquettes reprises) ---
const otherBoards = computed(() => (boards.data.value ?? []).filter((b) => b.id !== props.board.id).slice(0, 12))
async function moveToBoard(dest: { id: string; name: string }) {
  if (!task.value) return
  const full = await api<Board>(`/api/boards/${dest.id}`)
  const col = full.columns[0]
  if (!col) { toast.error(t('task.boardHasNoColumn')); return }
  const max = col.tasks.reduce((m, x) => Math.max(m, x.position), 0)
  const id = task.value.id
  if (!(await actions.moveTask(id, col.id, max + 65536))) return
  close()
  toast.success(t('task.movedToBoard', { name: dest.name }), { action: { label: t('common.open'), run: () => navigateTo(links.task(wsId.value, dest.id, id)) } })
}

const linkedRepo = computed(() => props.board.github?.find((g) => g.repo === task.value?.github?.repo))
const issueRepos = computed(() => (props.board.github ?? []).filter((g) => g.imported))
function copyBranch() {
  const name = branchName(task.value!.github!.number, task.value!.title)
  navigator.clipboard.writeText(name)
  toast.success(t('github.branchCopied', { name }))
}
const canCreateIssue = computed(() => {
  const tk = task.value
  return !!tk && props.canWrite && !!issueRepos.value.length && !tk.github && !tk.private_to && !tk.is_per_person && !tk.repeat && !tk.is_completed
})
const creatingIssue = ref(false)
async function createIssue(repoId: number) {
  const id = props.taskId
  const { repo, private: hidden, followed } = issueRepos.value.find((g) => g.repo_id === repoId)!
  if (!(await confirmDialog({ title: t('github.createIssueTitle', { repo }), message: `${t(followed ? 'github.createIssueFollowed' : 'github.createIssueMessage')}${hidden ? '' : ` ${t(followed ? 'github.publicFollowed' : 'github.publicRepo')}`}`, confirmLabel: t('github.createIssue') }))) return
  creatingIssue.value = true
  try {
    // Le texte ne se modifie plus dans Looty ensuite : la frappe en cours doit partir avec l'issue.
    await saveTitle()
    await saveDescription()
    const made = await actions.createIssue(id, repoId)
    toast.success(t('github.issueCreated', { number: made.github!.number }))
  } catch { /* `api` a déjà affiché l'erreur */ } finally { creatingIssue.value = false }
}

const parentModel = computed({ get: () => task.value?.parent_id ?? '', set: (id: string) => { if (task.value && id !== (task.value.parent_id ?? '')) actions.setParent(task.value.id, id || null) } })
// --- Dépendances ---
const byId = computed(() => indexTasks(allTasks(props.board)))
const deps = computed(() => {
  const tk = task.value
  if (!tk) return []
  const late = (a?: Task, b?: Task) => !!a && !!b && datesConflict(a, b)
  return [
    { side: 'blockedBy' as const, list: blockersOf(tk, byId.value, props.board.id).map((r) => ({ ...r, late: late(byId.value.get(r.id), tk) })) },
    { side: 'blocks' as const, list: blockedBy(tk, byId.value, props.board.id).map((r) => ({ ...r, late: late(tk, byId.value.get(r.id)) })) },
  ]
})
function setDep(side: 'blockedBy' | 'blocks', other: string, on: boolean) {
  const [waiting, blocker] = side === 'blockedBy' ? [props.taskId, other] : [other, props.taskId]
  actions.setBlocker(waiting, blocker, on).catch(() => { /* `api` a déjà affiché l'erreur */ })
}
function openDep(r: TaskRef) {
  if (r.board_id === props.board.id) emit('navigate', r.id)
  else navigateTo(links.task(wsId.value, r.board_id, r.id))
}

async function createSubtask(name: string, asIssue: boolean) {
  const made = await actions.createSubtask(props.taskId, name)
  if (!asIssue || !linkedRepo.value) return
  const t2 = await actions.createIssue(made.id, linkedRepo.value.repo_id)
  toast.success(t('github.issueCreated', { number: t2.github!.number }))
}

const menuOpen = ref(false)
const { setPersonal } = usePersonal()
// Partagée ↔ personnelle : l'autrice la rend personnelle, la propriétaire la repartage
// (sauf dans un tableau ou sous une tâche personnels).
const personalItems = computed<MenuItem[]>(() => {
  const tk = task.value
  if (!tk || !props.canWrite || tk.github || props.board.private_to || parent.value?.private_to) return []
  if (tk.private_to) return tk.private_to === user.value?.id ? [{ divider: true }, { label: t('personalItem.makeShared'), icon: Users, onSelect: () => setPersonal('task', tk.id, false) }] : []
  return [{ divider: true }, { label: t('personalItem.makePersonal'), icon: LockKeyhole, onSelect: () => setPersonal('task', tk.id, true, tk.title) }]
})
const menu = computed<MenuItem[]>(() => [
  ...openAside(links.task(wsId.value, props.board.id, props.taskId)),
  { label: t('common.copyLink'), icon: Link2, shortcut: ['mod', '.'], onSelect: copyLink },
  { label: t('task.copyId'), icon: Copy, onSelect: () => { navigator.clipboard.writeText(props.taskId); toast.success(t('common.copied')) } },
  ...(task.value?.github ? [{ label: t('github.copyBranchHint'), icon: GitBranch, shortcut: 'b', onSelect: copyBranch }] : []),
  ...openInAppItems(links.task(wsId.value, props.board.id, props.taskId)),
  ...(props.canWrite && task.value && !task.value.github && otherBoards.value.length
    ? [{ divider: true }, { heading: t('task.moveToBoard') }, ...otherBoards.value.map((b) => ({ label: b.name, icon: Kanban, onSelect: () => moveToBoard(b) }))]
    : []),
  ...personalItems.value,
  ...(props.canWrite && task.value ? [{ divider: true }, { label: t('common.delete'), icon: Trash2, danger: true, onSelect: async () => { if (await actions.deleteTask(task.value!)) close() } }] : []),
])

// Si la tâche disparaît (supprimée par quelqu'un d'autre), on ferme.
watch(task, (v, old) => { if (!v && old) close() })

// Animation à chaque changement de tâche
const body = ref<HTMLElement | null>(null)
watch(() => props.taskId, () => nextTick(() => body.value && motion.stagger(body.value.children, { y: 4, each: 0.02 })))
</script>

<template>
  <aside ref="panelEl" class="panel task-panel" :class="{ mobile: isMobile }" role="dialog" :aria-label="task?.title">
    <header class="panel-head">
      <nav class="panel-crumbs">
        <NuxtLink :to="links.board(wsId, board.id)" class="crumb"><Kanban :size="13" /> {{ board.name }}</NuxtLink>
        <ChevronRight :size="13" class="crumb-sep" aria-hidden="true" />
        <span class="crumb"><TaskStatusIcon v-if="task" v-bind="columnProgress(board, task.column_id)" :size="13" /> {{ column?.name }}</span>
      </nav>
      <span class="spacer" />
      <UiTooltip :text="t('shortcuts.prevTask')" shortcut="k"><UiButton size="sm" variant="ghost" :icon="ChevronUp" :disabled="!prevId" @click="prevId && emit('navigate', prevId)" /></UiTooltip>
      <UiTooltip :text="t('shortcuts.nextTask')" shortcut="j"><UiButton size="sm" variant="ghost" :icon="ChevronDown" :disabled="!nextId" @click="nextId && emit('navigate', nextId)" /></UiTooltip>
      <UiTooltip :text="t('common.copyLink')"><UiButton size="sm" variant="ghost" :icon="Link2" @click="copyLink" /></UiTooltip>
      <UiMenu v-model:open="menuOpen" :items="menu" placement="bottom-end"><UiButton size="sm" variant="ghost" :icon="MoreHorizontal" :aria-label="t('common.more')" /></UiMenu>
      <UiTooltip :text="t('common.close')" shortcut="esc"><UiButton size="sm" variant="ghost" :icon="X" @click="close" /></UiTooltip>
    </header>

    <div v-if="!task" class="panel-empty"><UiSpinner /></div>
    <div v-else class="panel-scroll">
      <div class="panel-grid">
        <div ref="body" class="panel-main">
          <nav v-if="parents.length" class="parents" :aria-label="t('task.parent')">
            <CornerLeftUp :size="13" aria-hidden="true" />
            <template v-for="(p, i) in parents" :key="p.id">
              <ChevronRight v-if="i" :size="12" class="crumb-sep" aria-hidden="true" />
              <NuxtLink :to="links.task(wsId, board.id, p.id)" class="parent-link truncate" @click.prevent="emit('navigate', p.id)">{{ p.title }}</NuxtLink>
            </template>
          </nav>
          <div class="title-row">
            <button ref="checkEl" class="big-check tp-check" :class="{ on: task.is_completed, partial: myValidated && !task.is_completed }" :disabled="!(canValidate ?? canWrite)" :title="t('task.markDone')" @click="toggleDone">
              <svg v-if="task.is_completed || myValidated" width="12" height="12" viewBox="0 0 10 10"><path d="M2 5.2 4.1 7.2 8 3" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
            </button>
            <textarea
              ref="titleEl"
              v-model="title"
              class="title tp-title"
              rows="1"
              :readonly="!canWrite"
              :placeholder="t('task.titlePlaceholder')"
              @input="autosize"
              @keydown.enter.prevent="($event.target as HTMLElement).blur()"
              @blur="saveTitle().catch(() => {})"
            />
          </div>

          <p v-if="awaited" class="mine-note" role="status"><Users :size="13" aria-hidden="true" /> {{ t('task.validatedForMe', { names: awaited }) }}</p>

          <TaskIssueBanner v-if="task.github" :issue="task.github" :closed="task.is_completed" :has-parent="!!parent" @copy-branch="copyBranch" />

          <p v-if="task.webhook" class="mine-note"><Webhook :size="13" aria-hidden="true" /> {{ t('boardHooks.from', { name: task.webhook }) }}</p>

          <div class="desc" @focusin="descFocused = true" @focusout="descFocused = false; saveDesc()">
            <EditorLite v-model="description" :editable="canWriteText" :placeholder="t(task.github ? 'github.noDescription' : 'task.descriptionPlaceholder')" />
            <a v-if="task.github && canWrite" class="desc-there" :href="task.github.url" target="_blank" rel="noopener"><ExternalLink :size="12" aria-hidden="true" /> {{ t('github.editThere') }}</a>
          </div>

          <TaskSubtasks
            :root="task.id"
            :children="children"
            :github="linkedRepo?.imported ? linkedRepo : null"
            :can-write="canWrite"
            :can-validate="canValidate"
            @create="createSubtask"
            @toggle="(s) => actions.toggleDone(s.id, user?.id)"
            @open="(s) => emit('navigate', s.id)"
          />
          <TaskAttachments :task-id="task.id" :can-write="canWrite" />
          <GraphRelatedPanel kind="task" :id="task.id" compact />
          <StudyLinked kind="task" :target-id="task.id" />
          <TaskActivity :task-id="task.id" :board="board" :can-write="canWrite" :repo="linkedRepo" />
        </div>

        <div class="panel-props tp-props">
          <div v-if="canCreateIssue" class="prop">
            <span class="prop-label">GitHub</span>
            <button v-if="issueRepos.length === 1" type="button" class="prop-val" :disabled="creatingIssue" :aria-busy="creatingIssue" @click="createIssue(issueRepos[0]!.repo_id)"><UiSpinner v-if="creatingIssue" :size="14" /><CircleDot v-else :size="14" class="faint" /> {{ t('github.createIssue') }}</button>
            <UiCombobox v-else :model-value="null" :items="issueRepos.map((g) => ({ value: g.repo_id, label: g.repo, hint: g.private ? t('github.private') : undefined }))" :placeholder="t('github.chooseRepo')" :width="300" @update:model-value="createIssue($event as number)">
              <button type="button" class="prop-val" :disabled="creatingIssue" :aria-busy="creatingIssue"><UiSpinner v-if="creatingIssue" :size="14" /><CircleDot v-else :size="14" class="faint" /> {{ t('github.createIssue') }}</button>
            </UiCombobox>
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('task.status') }}</span>
            <TaskStatusPicker v-model="columnModel" :board="board">
              <button class="prop-val" :disabled="!canWrite"><TaskStatusIcon v-bind="columnProgress(board, task.column_id)" :size="14" /> {{ column?.name }}</button>
            </TaskStatusPicker>
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('task.parent') }}</span>
            <TaskParentPicker v-model="parentModel" :board="board" :task="task">
              <button class="prop-val" :disabled="!canWrite"><ListTree :size="14" class="faint" /> <span class="truncate" :class="{ faint: !parent }">{{ parent?.title ?? t('task.noParent') }}</span></button>
            </TaskParentPicker>
          </div>
          <div v-for="d in deps" :key="d.side" class="prop" :data-deps="d.side">
            <span class="prop-label">{{ t(`taskLinks.${d.side}`) }}</span>
            <div class="deps">
              <div v-for="r in d.list" :key="r.id" class="dep">
                <button type="button" class="prop-val" :title="r.late ? t('taskLinks.datesConflict') : undefined" @click="openDep(r)">
                  <CircleCheck v-if="r.is_completed" :size="14" class="dep-ic done" :aria-label="t('taskLinks.done')" /><Hourglass v-else :size="14" class="dep-ic" aria-hidden="true" />
                  <span class="dep-title"><span class="truncate">{{ r.title }}</span><span v-if="r.late" class="dep-late">{{ t('taskLinks.datesConflict') }}</span></span>
                </button>
                <button v-if="canWrite" type="button" class="dep-x" :aria-label="t('taskLinks.remove', { title: r.title })" @click="setDep(d.side, r.id, false)"><X :size="13" /></button>
              </div>
              <TaskBlockerPicker v-if="canWrite" :board="board" :task="task" :side="d.side" :linked="d.list" @toggle="(id, on) => setDep(d.side, id, on)">
                <button type="button" class="prop-val"><Plus :size="14" class="faint" /> <span class="faint">{{ t('taskLinks.add') }}</span></button>
              </TaskBlockerPicker>
              <span v-else-if="!d.list.length" class="prop-val static faint">{{ t('task.noParent') }}</span>
            </div>
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('task.priority') }}</span>
            <TaskPriorityPicker v-model="priorityModel">
              <button class="prop-val" :disabled="!canWrite"><TaskPriorityIcon :priority="task.priority" :size="14" /> {{ t(`priority.${task.priority}`) }}</button>
            </TaskPriorityPicker>
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('task.assignees') }}</span>
            <TaskAssigneePicker v-model="assigneeModel" v-model:groups="groupsModel">
              <button class="prop-val wrap" :disabled="!canWrite">
                <span v-for="g in linkedGroups" :key="g!.id" class="lbl" :title="t('memberGroups.linkedTitle')"><span class="dot" :style="{ background: g!.color }" />@{{ g!.name }}</span>
                <template v-if="task.assignees.length">
                  <span class="avatars"><UiAvatar v-for="a in task.assignees.slice(0, 4)" :key="a" :name="member(a)?.name" :src="member(a)?.avatar_url" :size="18" ring /></span>
                  <span class="truncate">{{ task.assignees.length === 1 ? member(task.assignees[0])?.name : t('task.nAssignees', { count: task.assignees.length }) }}</span>
                </template>
                <template v-else><UserRound :size="14" class="faint" /> <span class="faint">{{ t('task.unassigned') }}</span></template>
              </button>
            </TaskAssigneePicker>
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('task.labels') }}</span>
            <TaskLabelPicker v-model="labelModel" :labels="board.labels" :github="linkedRepo" :can-create="canWrite" @create="createLabel">
              <button class="prop-val wrap" :disabled="!canWrite">
                <template v-if="task.labels.length">
                  <span v-for="l in task.labels" :key="l.id" class="lbl"><span class="dot" :style="{ background: l.color }" />{{ l.name }}</span>
                </template>
                <template v-else><Tag :size="14" class="faint" /> <span class="faint">{{ t('task.addLabels') }}</span></template>
              </button>
            </TaskLabelPicker>
          </div>
          <div class="prop">
            <span class="prop-label" :title="t('keywords.hint')">{{ t('keywords.label') }}</span>
            <AppKeywords kind="task" :id="task.id" :readonly="!canWrite" />
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('task.startDate') }}</span>
            <TaskDatePicker v-model="startModel">
              <button class="prop-val" :disabled="!canWrite"><CalendarClock :size="14" class="faint" /> <span :class="{ faint: !task.start_date }">{{ task.start_date ? formatDate(task.start_date) : t('task.noDate') }}</span></button>
            </TaskDatePicker>
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('task.dueDate') }}</span>
            <TaskDatePicker v-model="dueModel">
              <button class="prop-val" :disabled="!canWrite" :class="{ overdue: task.due_date && !task.is_completed && new Date(task.due_date) < new Date() }">
                <CalendarDays :size="14" class="faint" /> <span :class="{ faint: !task.due_date }">{{ task.due_date ? dueLabel(task.due_date) : t('task.noDate') }}</span>
              </button>
            </TaskDatePicker>
          </div>
          <div v-if="!task.github" class="prop">
            <span class="prop-label">{{ t('taskRepeat.label') }}</span>
            <UiCombobox v-model:open="repeatOpen" :model-value="task.repeat ?? ''" :items="repeatItems" :width="230" @update:model-value="(v) => setRepeat(String(v))">
              <button class="prop-val" :disabled="!canWrite" :title="t('taskRepeat.hint')">
                <Repeat :size="14" class="faint" /> <span :class="{ faint: !task.repeat }">{{ task.repeat ? t(`taskRepeat.${task.repeat}`) : t('taskRepeat.none') }}</span>
              </button>
            </UiCombobox>
          </div>
          <div class="prop">
            <span class="prop-label">{{ t('taskReminder.label') }}</span>
            <TaskReminders :reminders="task.reminders" :can-write="canWrite" @update="setReminders" />
          </div>

          <div class="prop">
            <span class="prop-label">{{ t('planning.event') }}</span>
            <TaskEventPicker v-model:open="eventOpen" :linked="!!task.event_id" @pick="linkEvent">
              <button class="prop-val" :disabled="!canWrite">
                <CalendarRange :size="14" class="faint" />
                <span v-if="task.event_id" class="truncate">{{ linkedEvent?.title ?? '…' }}<span v-if="task.event_start" class="faint"> · {{ dueLabel(task.event_start) }}</span></span>
                <span v-else class="faint">{{ t('planning.linkEvent') }}</span>
              </button>
            </TaskEventPicker>
            <NuxtLink v-if="task.event_id" :to="`${links.calendar(wsId)}?event=${task.event_id}`" class="prop-open" :title="t('planning.openEvent')"><ExternalLink :size="12" /></NuxtLink>
          </div>
          <div v-if="calLinks?.length || assignedToMe" class="prop">
            <span class="prop-label">{{ t('settings.caldav.calendar') }}</span>
            <template v-if="calLinks?.length">
              <div v-for="c in calLinks" :key="c.account_id" class="prop-val static" :title="c.remote_deleted ? t('settings.caldav.removedRemotely') : t('settings.caldav.lastSync', { time: relativeTime(c.last_synced_at) })">
                <span class="dot" :style="{ background: c.color || 'var(--accent)' }" />
                <span class="truncate" :class="{ faint: c.remote_deleted }">{{ c.name }}</span>
              </div>
            </template>
            <NuxtLink v-else :to="links.settings(wsId, 'calendars')" class="prop-val"><CalendarSync :size="14" class="faint" /> <span class="faint">{{ t('settings.caldav.connectShort') }}</span></NuxtLink>
          </div>

          <div class="prop-sep" />
          <label v-if="!task.github" class="prop-switch">
            <span><Users :size="14" class="faint" /> {{ t('task.perPerson') }}</span>
            <UiSwitch :model-value="task.is_per_person" :disabled="!canWrite" @update:model-value="setPerPerson" />
          </label>
          <p v-if="!task.github" class="prop-hint">{{ t('task.perPersonHint') }}</p>
          <label v-if="task.is_per_person" class="prop-switch">
            <span>{{ t('task.requireAll') }}</span>
            <UiSwitch :model-value="task.require_all_validations" :disabled="!canWrite" @update:model-value="setRequireAll" />
          </label>
          <div v-if="task.is_per_person && task.assignees.length" class="validations">
            <div v-for="a in task.assignees" :key="a" class="validation">
              <UiAvatar :name="member(a)?.name" :src="member(a)?.avatar_url" :size="18" />
              <span class="truncate">{{ member(a)?.name }}</span>
              <span class="v-state" :class="{ ok: task.validations.includes(a) && !task.wont_do?.includes(a) }">{{ task.wont_do?.includes(a) ? t('task.wontDoState') : task.validations.includes(a) ? t('task.validated') : t('task.pending') }}</span>
            </div>
            <p v-if="allWontDo" class="prop-hint">{{ t('task.wontDoAll') }}</p>
            <UiButton v-if="assignedToMe && (canValidate ?? canWrite)" size="sm" :variant="myWontDo ? 'primary' : 'ghost'" @click="actions.toggleWontDo(task.id)">{{ t('task.wontDo') }}</UiButton>
          </div>

          <div class="prop-sep" />
          <p v-if="colAge !== null" class="prop-meta" :class="{ stale: isStale }">{{ colAgeLabel }}</p>
          <p class="prop-meta">{{ t('task.createdAgo', { time: relativeTime(task.created_at) }) }}</p>
          <p class="prop-meta">{{ t('task.updatedAgo', { time: relativeTime(task.updated_at) }) }}</p>
        </div>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.panel {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  z-index: 20;
  width: min(940px, calc(100% - 80px));
  display: flex;
  flex-direction: column;
  background: var(--bg-panel);
  border-left: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
}
.panel.mobile { position: fixed; inset: 0; width: 100%; z-index: 60; border: none; padding-top: var(--safe-top); }
.panel-head { display: flex; align-items: center; gap: 2px; height: 46px; padding: 0 8px 0 16px; border-bottom: 1px solid var(--border); flex: none; }
.panel-crumbs { display: flex; align-items: center; gap: 6px; min-width: 0; font-size: var(--fs-sm); }
.crumb { display: inline-flex; align-items: center; gap: 6px; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
a.crumb:hover { color: var(--text); }
.crumb-sep { color: var(--text-3); flex: none; }
.panel-empty { flex: 1; display: grid; place-items: center; }
.panel-scroll { flex: 1; overflow-y: auto; }
.panel-grid { display: grid; grid-template-columns: minmax(0, 1fr) 300px; min-height: 100%; }
.panel-main { padding: 28px 32px 64px; display: flex; flex-direction: column; gap: 16px; min-width: 0; }
.parents { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 6px; color: var(--text-2); font-size: var(--fs-sm); margin-bottom: -8px; }
.parent-link { max-width: 100%; color: var(--text-2); }
.parent-link:hover { color: var(--text); }
.title-row { display: flex; align-items: flex-start; gap: 12px; }
.big-check {
  flex: none; margin-top: 7px; width: 20px; height: 20px; border-radius: 50%; border: 1.8px solid var(--text-3);
  display: grid; place-items: center; color: var(--text-on-accent); transition: background var(--dur-fast), border-color var(--dur-fast);
}
.big-check:hover:not(:disabled) { border-color: var(--accent); }
.big-check.on { background: var(--accent); border-color: var(--accent); }
.mine-note { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--text-2); font-size: var(--fs-sm); }
.big-check.partial { border-color: var(--accent); border-style: dashed; color: var(--accent); }
.title {
  flex: 1; border: none; outline: none; resize: none; background: transparent; overflow: hidden;
  font-family: var(--font-display); font-size: 26px; font-weight: var(--h-w, 600); letter-spacing: var(--h-ls, -0.018em); line-height: 1.25; padding: 0; color: var(--text);
}
.title::placeholder { color: var(--text-3); }
.big-check:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.desc { min-height: 60px; margin: -4px 0 8px; }
.desc :deep(.lite-editor) { font-size: 14.5px; }
.desc-there { display: inline-flex; align-items: center; gap: 5px; margin-top: 8px; color: var(--text-2); font-size: var(--fs-sm); }
.desc-there:hover { color: var(--text); text-decoration: underline; }
.desc-there:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; border-radius: var(--r-xs); }
.panel-props { border-left: 1px solid var(--border); padding: 8px 0 20px; display: flex; flex-direction: column; background: var(--bg-card); }
/* Propriétés : lignes fines, libellé à gauche et valeur à droite, comme les lignes du simulateur */
.prop { display: grid; grid-template-columns: 84px minmax(0, 1fr); align-items: start; column-gap: 8px; padding: 5px 8px 5px 16px; border-bottom: 1px solid var(--border); }
.prop-label { font-size: var(--fs-sm); color: var(--text-2); padding-top: 7px; }
.prop > :not(.prop-label) { grid-column: 2; }
.prop-open { display: grid; place-items: center; width: 24px; height: 24px; border-radius: var(--r-xs); color: var(--text-3); flex-shrink: 0; }
.prop-open:hover { background: var(--bg-hover); color: var(--text); }
.prop-val {
  display: flex; align-items: center; gap: 8px; width: 100%; min-height: 30px; padding: 4px 8px; border-radius: var(--r-sm);
  text-align: left; font-weight: 500; transition: background var(--dur-fast);
}
.prop-val.wrap { flex-wrap: wrap; }
.prop-val:hover:not(:disabled) { background: var(--bg-hover); }
.prop-val:focus-visible { outline: 2px solid var(--border-focus); outline-offset: -2px; }
.prop-val:disabled, .prop-val.static { cursor: default; }
.prop-val.static:hover { background: none; }
.prop-val.overdue { color: var(--red); }
.deps { min-width: 0; }
.dep { display: flex; align-items: center; }
.dep .prop-val { flex: 1; min-width: 0; }
.dep-ic { flex: none; color: var(--text-2); }
.dep-ic.done { color: var(--green); }
.dep-title { display: flex; flex-direction: column; min-width: 0; }
.dep-late { color: color-mix(in srgb, var(--red) 60%, var(--text)); font-size: var(--fs-xs); font-weight: 400; }
.dep-x { display: grid; place-items: center; flex: none; width: 24px; height: 24px; border-radius: var(--r-xs); color: var(--text-2); }
.dep-x:hover { background: var(--bg-hover); color: var(--text); }
.dep-x:focus-visible { outline: 2px solid var(--border-focus); }
.avatars { display: flex; }
.avatars > * + * { margin-left: -5px; }
.lbl { display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 8px; border-radius: var(--r-full); border: 1px solid var(--border); font-size: var(--fs-sm); }
.dot { width: 8px; height: 8px; border-radius: 50%; }
.prop-sep { height: 0; margin: 6px 0; }
.prop-switch { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 36px; padding: 0 16px; border-bottom: 1px solid var(--border); cursor: pointer; font-weight: 500; }
.prop-switch > span { display: flex; align-items: center; gap: 8px; }
.prop-hint { margin: 6px 16px; font-size: var(--fs-xs); color: var(--text-2); line-height: 1.45; }
.validations { display: flex; flex-direction: column; gap: 2px; padding: 4px 16px; }
.validation { display: flex; align-items: center; gap: 8px; height: 28px; font-size: var(--fs-sm); }
.validation .truncate { flex: 1; }
.v-state { font-size: var(--fs-xs); color: var(--text-2); }
.v-state.ok { color: var(--green); }
.prop-meta { margin: 0 16px 4px; font-family: var(--font-mono); font-size: var(--fs-xs); color: var(--text-2); }
.prop-meta.stale { color: color-mix(in srgb, var(--orange) 55%, var(--text)); font-weight: 500; }
@media (max-width: 1023px) {
  .panel-grid { grid-template-columns: 1fr; }
  .panel-props { order: -1; border-left: none; border-bottom: 1px solid var(--border); display: grid; grid-template-columns: 1fr; padding: 4px 0; }
  .prop-sep, .prop-meta, .prop-hint { grid-column: 1 / -1; }
  .prop-switch, .validations { grid-column: 1 / -1; }
  .panel-main { padding: 18px 16px 48px; }
  .title { font-size: 19px; }
}
</style>
