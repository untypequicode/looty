<script setup lang="ts">
import { CalendarDays } from 'lucide-vue-next'
import type { MyTask } from '~/types'
import { useQuickTask } from '~/composables/useQuickTask'
import { useWorkspace } from '~/composables/useWorkspace'
import { useBreakpoint } from '~/composables/useBreakpoint'
import { useI18n } from '~/composables/useI18n'

/** Échéance d'une ligne « ma tâche » : un bouton pour la reporter, un simple texte sans ce droit. */
const props = defineProps<{ task: MyTask; late?: boolean }>()
const { t, formatDate } = useI18n()
const { canPostpone, postpone } = useQuickTask(useWorkspace().wsId)
const { isMobile } = useBreakpoint()
const open = ref(false)
const due = computed({ get: () => props.task.due_date, set: (d) => { void postpone(props.task, d ?? null) } })
const text = computed(() => {
  const d = props.task.due_date
  return !d ? '' : props.late && !isMobile.value ? t('home.lateSince', { date: formatDate(d) }) : formatDate(d)
})
</script>

<template>
  <span v-if="canPostpone" class="qd" @click.prevent.stop>
    <TaskDatePicker v-model="due" v-model:open="open">
      <button type="button" class="qd-btn" :class="{ on: open }" :title="t('quickTask.postpone')" :aria-label="`${t('quickTask.postpone')} : ${task.title}${text ? ` (${text})` : ''}`">
        <CalendarDays :size="13" /><UiFlap v-if="text" :text="text" />
      </button>
    </TaskDatePicker>
  </span>
  <span v-else-if="text" class="qd qd-text"><CalendarDays :size="13" /><UiFlap :text="text" /></span>
</template>

<style scoped>
.qd { display: inline-flex; align-items: center; flex: none; margin-left: auto; font-size: var(--fs-sm); color: var(--text-2); font-variant-numeric: tabular-nums; white-space: nowrap; }
.qd-btn, .qd-text { display: inline-flex; align-items: center; gap: 5px; }
.qd-btn { height: 26px; margin: -5px -8px -5px 0; padding: 0 8px; border-radius: var(--r-sm); color: inherit; font: inherit; transition: background var(--dur-fast) var(--ease); }
.qd-btn:hover, .qd-btn.on { background: var(--bg-active); }
.qd-btn:focus-visible { outline: 2px solid var(--border-focus); outline-offset: -1px; }
@media (pointer: coarse) { .qd-btn { height: 36px; margin-block: -10px; } }
</style>
