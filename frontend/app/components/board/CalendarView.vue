<script setup lang="ts">
import { ChevronLeft, ChevronRight, CalendarPlus, CheckCircle2 } from 'lucide-vue-next'
import type { Board, Task } from '~/types'
import { api } from '~/composables/api'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useAccess } from '~/composables/useAccess'
import { useI18n } from '~/composables/useI18n'
import { useCalendarEvents, useLootyCalendars, useCalendarInvalidate, startOfDay, startOfWeek, addDays, sameDay, onDay, type CalEvent } from '~/composables/useCalendar'
import { allTasks } from '~/composables/useBoard'
import { isTimed, timeOf } from '~/utils/dates'

/**
 * Vue calendrier d'un tableau : ses tâches (échéance, heure) et les événements de son
 * calendrier Looty (créé à la demande, couleur au choix).
 */
const props = defineProps<{ board: Board; fullBoard: Board }>()
const emit = defineEmits<{ open: [t: Task] }>()
const { wsId } = useWorkspace()
const { can } = useAccess(wsId)
const { t, dateLocale } = useI18n()
const invalidate = useCalendarInvalidate()
const cursor = ref(new Date())
const first = computed(() => startOfWeek(new Date(cursor.value.getFullYear(), cursor.value.getMonth(), 1)))
const days = computed(() => Array.from({ length: 42 }, (_, i) => addDays(first.value, i)))
const to = computed(() => addDays(first.value, 42))
const { data } = useCalendarEvents(wsId, first, to)
const { data: cals } = useLootyCalendars(wsId)
const cal = computed(() => cals.value?.find((c) => c.board_id === props.fullBoard.id))
const events = computed(() => (data.value?.events ?? []).filter((e) => cal.value && e.calendar_id === cal.value.id))
const tasks = computed(() => allTasks(props.board).filter((tk) => tk.due_date))
const tasksOn = (d: Date) => tasks.value.filter((tk) => {
  const due = new Date(tk.due_date!)
  // Date « jour » (midi UTC) : comparer la date UTC.
  return isTimed(tk.due_date) ? sameDay(due, d) : due.getUTCFullYear() === d.getFullYear() && due.getUTCMonth() === d.getMonth() && due.getUTCDate() === d.getDate()
}).sort((a, b) => +new Date(a.due_date!) - +new Date(b.due_date!))
const monthLabel = computed(() => cursor.value.toLocaleDateString(dateLocale.value, { month: 'long', year: 'numeric' }))
const weekdays = computed(() => Array.from({ length: 7 }, (_, i) => addDays(startOfWeek(new Date()), i).toLocaleDateString(dateLocale.value, { weekday: 'short' })))
const today = startOfDay(new Date())
const time = (e: CalEvent) => (e.all_day ? '' : new Date(e.starts_at).toLocaleTimeString(dateLocale.value, { hour: '2-digit', minute: '2-digit' }))
function move(n: number) { cursor.value = new Date(cursor.value.getFullYear(), cursor.value.getMonth() + n, 1) }
const creating = ref(false)
async function createCalendar() {
  creating.value = true
  try {
    await api(`/api/workspaces/${wsId.value}/planning/calendars`, { method: 'POST', body: { board_id: props.fullBoard.id, color: '#4cb782' } })
    invalidate(wsId.value)
  } finally { creating.value = false }
}
</script>

<template>
  <div class="bc">
    <div class="bc-head">
      <UiButton size="sm" variant="ghost" :icon="ChevronLeft" :aria-label="t('calendar.previous')" @click="move(-1)" />
      <UiButton size="sm" @click="cursor = new Date()">{{ t('calendar.today') }}</UiButton>
      <UiButton size="sm" variant="ghost" :icon="ChevronRight" :aria-label="t('calendar.next')" @click="move(1)" />
      <h2 class="bc-month">{{ monthLabel }}</h2>
      <span class="spacer" />
      <NuxtLink v-if="cal" :to="links.calendar(wsId)" class="bc-cal"><i :style="{ background: cal.color }" /> {{ cal.name }}</NuxtLink>
      <UiButton v-else-if="can.editCalendar || can.manageBoards" size="sm" :icon="CalendarPlus" :loading="creating" @click="createCalendar">{{ t('planning.createBoardCalendar') }}</UiButton>
    </div>
    <div class="bc-grid">
      <div v-for="w in weekdays" :key="w" class="bc-wd">{{ w }}</div>
      <div v-for="d in days" :key="+d" class="bc-cell" :class="{ out: d.getMonth() !== cursor.getMonth(), today: sameDay(d, today) }">
        <span class="bc-num">{{ d.getDate() }}</span>
        <NuxtLink v-for="e in events.filter((e) => onDay(e, d))" :key="e.id" :to="`${links.calendar(wsId)}?event=${e.event_id}`" class="bc-ev" :style="cal?.color ? { '--c': cal.color } : undefined">
          <span v-if="time(e)" class="bc-time">{{ time(e) }}</span>{{ e.summary }}
        </NuxtLink>
        <button v-for="tk in tasksOn(d)" :key="tk.id" class="bc-task" :class="{ done: tk.is_completed }" @click="emit('open', tk)">
          <CheckCircle2 v-if="tk.is_completed" :size="11" />
          <span v-if="isTimed(tk.due_date)" class="bc-time">{{ timeOf(tk.due_date) }}</span>
          <span class="truncate">{{ tk.title }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* Vue calendrier du tableau : grammaire du calendrier (pCal) — en-têtes calmes, numéros en mono,
   événements en blocs teintés avec une bordure complète (jamais de trait latéral). */
.bc { padding: 12px 20px 24px; display: flex; flex-direction: column; gap: 12px; height: 100%; overflow: auto; }
.bc-head { display: flex; align-items: center; gap: 6px; }
.bc-month { margin: 0 0 0 8px; font-family: var(--font-display); font-size: 20px; font-weight: var(--h-w, 600); letter-spacing: var(--h-ls, -0.01em); text-transform: capitalize; color: var(--text); }
.bc-cal { display: inline-flex; align-items: center; gap: 6px; font-size: var(--fs-sm); color: var(--text-2); padding: 4px 8px; border-radius: var(--r-sm); border: 1px solid var(--border); }
.bc-cal:hover { color: var(--text); background: var(--bg-hover); }
.bc-cal i { width: 8px; height: 8px; border-radius: 50%; }
.bc-grid { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card); overflow: hidden; }
.bc-wd { padding: 8px 10px; font-size: var(--fs-xs); font-weight: 500; color: var(--text-2); text-transform: uppercase; letter-spacing: 0.04em; border-bottom: 1px solid var(--border); }
.bc-wd:not(:nth-child(7n)) , .bc-cell:not(:nth-child(7n)) { border-right: 1px solid var(--border); }
.bc-cell { min-height: 108px; padding: 4px; display: flex; flex-direction: column; gap: 2px; border-bottom: 1px solid var(--border); min-width: 0; }
.bc-cell:nth-last-child(-n + 7) { border-bottom: 0; }
.bc-cell.out { background: var(--bg-panel); }
.bc-cell.out .bc-num { color: var(--text-4); }
.bc-num { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); padding: 1px 6px; align-self: flex-start; border-radius: var(--r-sm); font-variant-numeric: tabular-nums; }
.bc-cell.today .bc-num { background: var(--accent); color: var(--text-on-accent); font-weight: 600; }
.bc-ev {
  --c: var(--accent);
  display: block; padding: 1px 6px; border-radius: var(--r-xs); font-size: 11.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  background: color-mix(in srgb, var(--c) 16%, var(--bg-card)); border: 1px solid color-mix(in srgb, var(--c) 40%, transparent); color: var(--text);
}
.bc-ev:hover { background: color-mix(in srgb, var(--c) 24%, var(--bg-card)); }
.bc-task { display: flex; align-items: center; gap: 4px; padding: 1px 6px; border-radius: var(--r-xs); font-size: 11.5px; text-align: left; background: var(--bg-elevated); border: 1px solid var(--border); color: var(--text); min-width: 0; }
.bc-task:hover { border-color: var(--border-strong); background: var(--bg-hover); }
.bc-task.done { color: var(--text-3); text-decoration: line-through; }
.bc-ev:focus-visible, .bc-task:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.bc-time { font-family: var(--font-mono); font-size: 10.5px; font-variant-numeric: tabular-nums; color: var(--text-2); margin-right: 4px; flex-shrink: 0; }
@media (max-width: 760px) { .bc-cell { min-height: 72px; } .bc-ev, .bc-task { font-size: 10.5px; } }
</style>
