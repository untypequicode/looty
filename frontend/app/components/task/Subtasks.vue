<script setup lang="ts">
import { Plus, ListTree } from 'lucide-vue-next'
import type { Task } from '~/types'
import { motion } from '~/composables/useMotion'

const props = defineProps<{ subtasks: Task[]; canWrite: boolean }>()
const emit = defineEmits<{
  (e: 'create', title: string): void
  (e: 'toggle', t: Task): void
  (e: 'open', t: Task): void
}>()
const adding = ref(false)
const value = ref('')
const input = ref<HTMLInputElement | null>(null)
const done = computed(() => props.subtasks.filter((s) => s.is_completed).length)

function start() {
  adding.value = true
  nextTick(() => input.value?.focus())
}
function submit() {
  if (value.value.trim()) emit('create', value.value.trim())
  value.value = ''
}
function toggle(s: Task, e: MouseEvent) {
  motion.pulse(e.currentTarget as Element)
  emit('toggle', s)
}
</script>

<template>
  <section v-if="canWrite || subtasks.length" class="st tp-section">
    <header class="st-head tp-section-h">
      <ListTree :size="15" />
      <h3 class="st-title tp-section-title">{{ $t('task.subtasks') }}</h3>
      <span v-if="subtasks.length" class="st-count tp-count">{{ done }}/{{ subtasks.length }}</span>
      <div v-if="subtasks.length" class="st-bar" role="presentation"><div :style="{ width: `${(done / subtasks.length) * 100}%` }" /></div>
      <span class="spacer" />
      <UiButton v-if="canWrite" size="xs" variant="ghost" :icon="Plus" :aria-label="$t('task.addSubtask')" @click="start" />
    </header>
    <div class="st-list">
      <div v-for="s in subtasks" :key="s.id" class="st-row tp-row" :class="{ done: s.is_completed }" @click="emit('open', s)">
        <button class="st-check tp-ck" :class="{ on: s.is_completed }" :disabled="!canWrite" :aria-pressed="s.is_completed" :aria-label="s.title" @click.stop="toggle(s, $event)">
          <svg v-if="s.is_completed" width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 5.2 4.1 7.2 8 3" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </button>
        <span class="st-name truncate" :class="{ done: s.is_completed }">{{ s.title }}</span>
        <TaskPriorityIcon v-if="s.priority" :priority="s.priority" :size="13" />
      </div>
      <form v-if="adding" class="st-row tp-row adding" @submit.prevent="submit">
        <span class="st-check tp-ck" />
        <input ref="input" v-model="value" :placeholder="$t('task.subtaskPlaceholder')" @keydown.esc="adding = false" @blur="!value.trim() && (adding = false)" />
      </form>
      <button v-else-if="canWrite && !subtasks.length" class="st-empty tp-empty" @click="start"><Plus :size="14" /> {{ $t('task.addSubtask') }}</button>
    </div>
  </section>
</template>

<style scoped>
/* Section du panneau : carte calme, en-tête de panneau, lignes fines (grammaire du simulateur). */
.st { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card); overflow: hidden; }
.st-head { display: flex; align-items: center; gap: 8px; min-height: 44px; padding: 6px 10px 6px 16px; color: var(--text-2); }
.st-title { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: var(--colh-w, 600); color: var(--text); }
.st-count { font-family: var(--font-mono); font-size: var(--fs-xs); color: var(--text-2); font-variant-numeric: tabular-nums; }
.st-bar { width: 56px; height: 4px; border-radius: 4px; background: var(--bg-active); overflow: hidden; }
.st-bar > div { height: 100%; background: var(--green); transition: width var(--dur-slow) var(--ease-out); }
.st-list { display: flex; flex-direction: column; }
.st-row { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 16px; border-top: 1px solid var(--border); cursor: pointer; font-size: var(--fs-md); transition: background var(--dur-fast); }
.st-row:hover { background: var(--bg-hover); }
.st-row.adding { cursor: default; background: var(--bg-hover); }
.st-row input { flex: 1; border: none; outline: none; background: transparent; color: var(--text); font: inherit; }
.st-check {
  width: 15px; height: 15px; border-radius: 50%; border: 1.5px solid var(--text-3); display: grid; place-items: center; flex: none;
  color: var(--text-on-accent); transition: background var(--dur-fast), border-color var(--dur-fast);
}
.st-check:hover:not(:disabled) { border-color: var(--accent); }
.st-check:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.st-check.on { background: var(--accent); border-color: var(--accent); }
.st-name { flex: 1; }
.st-name.done { color: var(--text-3); text-decoration: line-through; }
.st-empty { display: flex; align-items: center; gap: 8px; width: 100%; margin: 0; text-align: left; color: var(--text-2); padding: 10px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); }
.st-empty:hover { background: var(--bg-hover); color: var(--text); }
@media (prefers-reduced-motion: reduce) { .st-bar > div { transition: none; } }
</style>
