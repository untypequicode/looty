<script setup lang="ts">
import { ChevronRight, Plus, ListTree, Repeat } from 'lucide-vue-next'
import type { Board, Task } from '~/types'
import { columnProgress, allTasks } from '~/composables/useBoard'
import { useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { useAuth } from '~/composables/useAuth'
import { doneFor } from '~/utils/taskState'

const props = defineProps<{ board: Board; fullBoard: Board; canWrite: boolean; canValidate?: boolean; focusedId?: string | null }>()
const emit = defineEmits<{
  (e: 'open', t: Task): void
  (e: 'toggle', t: Task, ev: MouseEvent): void
  (e: 'menu', t: Task, ev: MouseEvent): void
  (e: 'create', columnId: string, title: string, atTop: boolean): void
  /** Formulaire complet de création dans cette colonne, avec le titre déjà saisi. */
  (e: 'expand', columnId: string, title: string, atTop: boolean): void
}>()
const { member } = useWorkspace()
const { formatDate } = useI18n()
const { user } = useAuth()
const collapsed = ref<Record<string, boolean>>({})
const adding = ref<string | null>(null)

const subCount = computed(() => {
  const m = new Map<string, [number, number]>()
  for (const tk of allTasks(props.fullBoard)) {
    if (!tk.parent_id) continue
    const cur = m.get(tk.parent_id) ?? [0, 0]
    m.set(tk.parent_id, [cur[0] + (doneFor(tk, user.value?.id) ? 1 : 0), cur[1] + 1])
  }
  return m
})

const dueRel = useDueRel()
function dueTone(tk: Task) {
  if (!tk.due_date || tk.is_completed) return ''
  const diff = new Date(tk.due_date).getTime() - Date.now()
  return diff < 0 ? 'overdue' : diff < 2 * 86400000 ? 'soon' : ''
}
</script>

<template>
  <div class="list-view">
    <section v-for="col in board.columns" :key="col.id" class="lv-group">
      <header class="lv-head" @click="collapsed[col.id] = !collapsed[col.id]">
        <ChevronRight :size="13" class="lv-chev" :class="{ open: !collapsed[col.id] }" />
        <TaskStatusIcon v-bind="columnProgress(fullBoard, col.id)" :size="14" />
        <span class="lv-name">{{ col.name }}</span>
        <!-- La clé rejoue l'animation du compteur de certains thèmes quand il change. -->
          <span :key="col.tasks.length" class="lv-count tabular">{{ col.tasks.length }}</span>
        <span class="spacer" />
        <button v-if="canWrite" class="lv-add" @click.stop="adding = col.id; collapsed[col.id] = false"><Plus :size="14" /></button>
      </header>
      <div v-show="!collapsed[col.id]">
        <div v-if="adding === col.id" class="lv-quick">
          <BoardQuickAdd start-open :placeholder="$t('task.titlePlaceholder')" @create="(title) => emit('create', col.id, title, true)" @expand="(title) => emit('expand', col.id, title, true)" @close="adding = null" />
        </div>
        <div
          v-for="tk in col.tasks"
          :key="tk.id"
          class="lv-row"
          :class="{ focused: focusedId === tk.id, done: tk.is_completed }"
          :data-task-id="tk.id"
          @click="emit('open', tk)"
          @contextmenu.prevent="emit('menu', tk, $event)"
        >
          <span class="lv-prio"><TaskPriorityIcon :priority="tk.priority" :size="14" /></span>
          <button class="lv-status" :disabled="!(canValidate ?? canWrite)" @click.stop="emit('toggle', tk, $event)">
            <TaskStatusIcon v-bind="tk.is_completed ? { done: true } : columnProgress(fullBoard, col.id)" :size="15" />
          </button>
          <span class="lv-title truncate">{{ tk.title }}</span>
          <span v-if="subCount.get(tk.id)" class="lv-sub"><ListTree :size="12" />{{ subCount.get(tk.id)![0] }}/{{ subCount.get(tk.id)![1] }}</span>
          <span class="lv-labels">
            <span v-for="l in tk.labels.slice(0, 3)" :key="l.id" class="lv-label" :style="{ '--label': l.color }"><span class="dot" :style="{ background: l.color }" />{{ l.name }}</span>
          </span>
          <span class="lv-due" :class="dueTone(tk)"><UiFlap v-if="tk.due_date" :text="formatDate(tk.due_date)" /><Repeat v-if="tk.repeat" :size="11" class="lv-repeat" :aria-label="$t('taskRepeat.label')" /></span>
          <span v-if="dueRel(tk.due_date, tk.is_completed)" class="due-rel" :data-rel="dueRel(tk.due_date, tk.is_completed)!.kind">{{ dueRel(tk.due_date, tk.is_completed)!.text }}</span>
          <span class="lv-assignees">
            <UiAvatar v-for="a in tk.assignees.slice(0, 3)" :key="a" :name="member(a)?.name" :src="member(a)?.avatar_url" :size="18" ring />
          </span>
        </div>
        <div v-if="!col.tasks.length && adding !== col.id" class="lv-empty">{{ $t('board.emptyColumn') }}</div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.list-view { flex: 1; overflow-y: auto; padding: 4px 20px 48px; }
.lv-group + .lv-group { margin-top: 2px; }
.lv-head {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 12px 12px 4px;
  background: var(--bg);
  cursor: pointer;
  user-select: none;
}
.lv-chev { color: var(--text-3); transition: transform var(--dur) var(--ease); }
.lv-chev.open { transform: rotate(90deg); }
.lv-name { font-family: var(--font-display); font-size: 14px; font-weight: 600; }
.lv-count { color: var(--text-3); font-size: 12px; }
.lv-add { width: 24px; height: 24px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-3); }
.lv-add:hover { background: var(--bg-active); color: var(--text); }
.lv-quick { padding: 6px 12px; }
.lv-row {
  display: flex;
  align-items: center;
  gap: 12px;
  height: 42px;
  padding: 0 12px;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
  transition: background var(--dur-fast);
}
.lv-row:hover { background: var(--bg-hover); }
.lv-row.focused { background: var(--bg-selected); box-shadow: inset 2px 0 0 var(--accent); }
.lv-row.done .lv-title { color: var(--text-3); }
.lv-prio { flex: none; display: grid; }
.lv-status { flex: none; display: grid; place-items: center; width: 20px; height: 20px; border-radius: 50%; }
.lv-status:hover:not(:disabled) { background: var(--bg-active); }
.lv-title { flex: 1; min-width: 0; font-weight: 500; }
.lv-sub { display: flex; align-items: center; gap: 3px; font-size: var(--fs-xs); color: var(--text-3); flex: none; }
.lv-labels { display: flex; gap: 4px; flex: none; width: 120px; overflow: hidden; }
.lv-label {
  display: inline-flex; align-items: center; gap: 4px; height: 20px; padding: 0 7px; border-radius: var(--r-full);
  border: 1px solid var(--border); font-size: 11.5px; color: var(--text-2); max-width: 120px; overflow: hidden; white-space: nowrap;
}
.lv-label .dot { width: 7px; height: 7px; border-radius: 50%; flex: none; }
.due-rel { display: none; }
.lv-due { font-size: var(--fs-sm); color: var(--text-2); width: 110px; text-align: right; flex: none; font-variant-numeric: tabular-nums; }
.lv-repeat { margin-left: 3px; vertical-align: -1px; }
.lv-due.overdue { color: var(--red); }
.lv-due.soon { color: var(--orange); }
.lv-assignees { display: flex; width: 64px; justify-content: flex-end; flex: none; }
.lv-assignees > * + * { margin-left: -5px; }
.lv-empty { padding: 10px 12px; color: var(--text-4); font-size: var(--fs-sm); }
@media (max-width: 639px) {
  .lv-labels, .lv-sub { display: none; }
  .lv-row { padding: 0 12px; height: 46px; }
  .lv-due { width: auto; }
}
</style>
