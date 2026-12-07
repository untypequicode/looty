<script setup lang="ts">
import { Bell } from 'lucide-vue-next'
import type { TaskReminder } from '~/types'
import { useI18n } from '~/composables/useI18n'
import { useAuth } from '~/composables/useAuth'
import { reminderLabel, REMINDER_PRESETS } from '~/utils/reminders'

/** `null` : rappel par défaut de chaque personne assignée ; `[]` : aucun. */
const props = defineProps<{ reminders?: TaskReminder[] | null; canWrite: boolean }>()
const emit = defineEmits<{ (e: 'update', v: TaskReminder[] | null): void }>()
const { t, formatDate } = useI18n()
const { user } = useAuth()
const open = ref(false)

const DEFAULT = 'default'
const list = computed(() => props.reminders ?? [])
const keyOf = (r: TaskReminder) => (r.before != null ? `b${r.before}` : `a${r.at}`)
const selected = computed<string[]>(() => (props.reminders == null ? [DEFAULT] : list.value.map(keyOf)))

const items = computed(() => [
  { value: DEFAULT, label: t('taskReminder.default'), hint: reminderLabel(user.value?.default_reminder_minutes ?? null, t) },
  ...REMINDER_PRESETS.map((m) => ({ value: `b${m}`, label: reminderLabel(m, t) })),
  ...list.value.filter((r) => r.at).map((r) => ({ value: keyOf(r), label: dateLabel(r.at!) })),
])
function dateLabel(iso: string) {
  const d = new Date(iso)
  return `${formatDate(iso)} · ${d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`
}
function onPick(v: string | string[]) {
  const next = (Array.isArray(v) ? v : [v]) as string[]
  const had = selected.value.includes(DEFAULT)
  if (next.includes(DEFAULT) && !had) return emit('update', null)
  const keep = next.filter((k) => k !== DEFAULT)
  emit('update', keep.map((k) => (k[0] === 'b' ? { before: Number(k.slice(1)) } : { at: k.slice(1) })))
}
function addDate(e: Event) {
  const input = e.target as HTMLInputElement
  if (!input.value) return
  const at = new Date(input.value).toISOString()
  input.value = ''
  if (list.value.some((r) => r.at === at) || list.value.length >= 8) return
  emit('update', [...list.value, { at }])
}
const summary = computed(() => {
  if (props.reminders == null) return t('taskReminder.defaultShort', { when: reminderLabel(user.value?.default_reminder_minutes ?? null, t) })
  if (!list.value.length) return t('taskReminder.none')
  return list.value.map((r) => (r.before != null ? reminderLabel(r.before, t) : dateLabel(r.at!))).join(', ')
})
</script>

<template>
  <div class="rem">
    <UiCombobox v-model:open="open" :model-value="selected" multiple :items="items" :width="260" @update:model-value="onPick">
      <button class="prop-val" :disabled="!canWrite" :title="t('taskReminder.hint')">
        <Bell :size="14" class="faint" /> <span class="truncate" :class="{ faint: reminders == null || !list.length }">{{ summary }}</span>
      </button>
    </UiCombobox>
    <label v-if="canWrite" class="at" :title="t('taskReminder.addDate')">
      <span>{{ t('taskReminder.addDate') }}</span>
      <input type="datetime-local" @change="addDate" />
    </label>
  </div>
</template>

<style scoped>
.rem { display: flex; flex-direction: column; align-items: stretch; gap: 2px; min-width: 0; }
/* Même valeur de propriété que le panneau (ligne fine, libellé à gauche, valeur à droite). */
.prop-val {
  display: flex; align-items: center; gap: 8px; width: 100%; min-height: 30px; padding: 4px 8px; border-radius: var(--r-sm);
  text-align: left; font-weight: 500; color: var(--text); transition: background var(--dur-fast);
}
.prop-val:hover:not(:disabled) { background: var(--bg-hover); }
.prop-val:disabled { cursor: default; }
.at { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 6px; padding: 0 8px 4px; font-size: var(--fs-xs); color: var(--text-2); }
.at > span { white-space: nowrap; }
.at input { flex: 1 1 150px; min-width: 0; max-width: 100%; font-family: var(--font-mono); font-size: var(--fs-xs); background: var(--bg-input); color: var(--text); border: 1px solid var(--border-strong); border-radius: var(--r-xs); padding: 1px 4px; }
.at input:focus { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
</style>
