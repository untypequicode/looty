<script setup lang="ts">
import { CalendarDays, ListTree, Check, X, Users, Repeat, LockKeyhole } from 'lucide-vue-next'
import type { Task } from '~/types'
import { useWorkspace } from '~/composables/useWorkspace'
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'

const props = defineProps<{
  task: Task
  subtasks: Task[]
  focused?: boolean
  canWrite?: boolean
  /** Valider / terminer (rôle « valider », possible sans droit de modification). */
  canValidate?: boolean
}>()
const emit = defineEmits<{
  (e: 'open', t: Task): void
  (e: 'toggle', t: Task, ev: MouseEvent): void
  (e: 'menu', t: Task, ev: MouseEvent): void
}>()

const { member, boards } = useWorkspace()
const route = useRoute()
// Tâche personnelle dans un tableau partagé (dans un tableau personnel, toutes le sont).
const personalMark = computed(() => !!props.task.private_to && !boards.data.value?.find((b) => b.id === route.params.board)?.private_to)
const { user } = useAuth()
const { formatDate, locale } = useI18n()
const dueRel = useDueRel()

const due = computed(() => {
  if (!props.task.due_date) return null
  const d = new Date(props.task.due_date)
  const now = new Date()
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
  const day = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const tone = props.task.is_completed ? '' : day < today ? 'overdue' : day - today <= 2 * 86400000 ? 'soon' : ''
  // Jour de la semaine et numéro : repris par certains thèmes (bloc date de Sumi).
  const weekday = d.toLocaleDateString(locale.value, { weekday: 'short' }).replace('.', '')
  const month = d.toLocaleDateString(locale.value, { month: 'short' }).replace('.', '')
  return { label: formatDate(d), tone, weekday, day: String(d.getDate()), month }
})
const rel = computed(() => dueRel(props.task.due_date, props.task.is_completed, allWontDo.value))
const subDone = computed(() => props.subtasks.filter((s) => s.is_completed).length)
const myWontDo = computed(() => props.task.is_per_person && !!user.value && !!props.task.wont_do?.includes(user.value.id))
const myValidation = computed(() => props.task.is_per_person && !!user.value && props.task.validations.includes(user.value.id) && !myWontDo.value)
const allWontDo = computed(() => props.task.is_per_person && props.task.assignees.length > 0 && props.task.assignees.every((a) => props.task.wont_do?.includes(a)))
// État lisible par les thèmes (tampon, palette) : « done », « cancelled » ou rien ; masqué par défaut.
const status = computed(() => (props.task.is_completed ? 'done' : allWontDo.value ? 'cancelled' : undefined))
const stampText = computed(() => (status.value === 'done' ? 'task.stampDone' : status.value === 'cancelled' ? 'task.stampCancelled' : due.value?.tone === 'overdue' ? 'task.stampLate' : null))
const validationText = computed(() => {
  if (!props.task.is_per_person) return null
  const total = props.task.assignees.length || 1
  const wont = props.task.wont_do?.length ?? 0
  return `${props.task.validations.length - wont}/${total}${wont ? ` · ${wont}✕` : ''}`
})
</script>

<template>
  <article
    class="card"
    :class="{ focused, done: task.is_completed }"
    :data-status="allWontDo ? 'cancelled' : task.is_completed ? 'done' : undefined"
    :data-task-id="task.id"
    :data-status="status"
    :data-overdue="due?.tone === 'overdue' ? '' : undefined"
    tabindex="-1"
    @click="emit('open', task)"
    @contextmenu.prevent="emit('menu', task, $event)"
  >
    <span v-if="task.labels.length" class="card-tag" aria-hidden="true" :style="{ '--tag-c': task.labels[0]!.color }">{{ task.labels[0]!.name }}</span>
    <div class="card-head">
      <button
        v-if="canValidate ?? canWrite"
        class="card-check"
        :class="{ on: task.is_completed, partial: myValidation && !task.is_completed, wont: (myWontDo || allWontDo) && !task.is_completed }"
        :aria-label="$t('task.markDone')"
        :title="allWontDo ? $t('task.wontDoAll') : myWontDo ? $t('task.wontDoState') : undefined"
        @click.stop="emit('toggle', task, $event)"
      >
        <Check v-if="task.is_completed || myValidation" :size="11" :stroke-width="3" />
        <X v-else-if="myWontDo || allWontDo" :size="11" :stroke-width="3" />
      </button>
      <h4 class="card-title">{{ task.title }}</h4>
      <span v-if="task.assignees.length" class="card-avatars">
        <UiAvatar
          v-for="a in task.assignees.slice(0, 3)"
          :key="a"
          :name="member(a)?.name"
          :src="member(a)?.avatar_url"
          :size="18"
          ring
          :class="{ validated: task.is_per_person && task.validations.includes(a) && !task.wont_do?.includes(a) }"
        />
      </span>
    </div>
    <div v-if="task.priority || task.labels.length || due || rel || subtasks.length || validationText || personalMark" class="card-meta">
      <span v-if="personalMark" class="chip icon-only" :title="$t('personalItem.title')"><LockKeyhole :size="12" /></span>
      <span v-if="task.priority" class="chip icon-only" :title="$t(`priority.${task.priority}`)"><TaskPriorityIcon :priority="task.priority" :size="13" /></span>
      <span v-for="l in task.labels.slice(0, 3)" :key="l.id" class="chip label" :style="{ '--label': l.color }"><span class="dot" :style="{ background: l.color }" />{{ l.name }}</span>
      <span v-if="task.labels.length > 3" class="chip">+{{ task.labels.length - 3 }}</span>
      <span v-if="due" :key="due.label" class="chip due" :class="due.tone" :title="due.label" :data-weekday="due.weekday" :data-day="due.day"><CalendarDays :size="12" /><UiFlap :text="due.label" /><Repeat v-if="task.repeat" :size="11" :aria-label="$t('taskRepeat.label')" /></span>
      <span v-if="rel" class="due-rel" :data-rel="rel.kind">{{ rel.text }}</span>
      <span v-if="subtasks.length" class="chip" :class="{ complete: subDone === subtasks.length }"><ListTree :size="12" />{{ subDone }}/{{ subtasks.length }}</span>
      <span v-if="task.is_per_person && task.assignees.length" class="card-seals" aria-hidden="true"><i v-for="a in task.assignees" :key="a" :class="{ on: task.validations.includes(a) && !task.wont_do?.includes(a) }" /></span>
      <span v-if="validationText" class="chip chip-validation visa" :title="$t('task.perPerson')"><Users :size="12" />{{ validationText }}</span>
    </div>
    <!-- Bloc date propre à certains thèmes (Sumi), masqué par défaut. -->
    <span v-if="due" class="card-dblock" :class="due.tone" aria-hidden="true"><small>{{ due.weekday }}</small><b>{{ due.day }}</b></span>
    <!-- Talon et tampon propres à Tampon, masqués par défaut. -->
    <span v-if="due" class="card-stub" aria-hidden="true"><b>{{ due.day }}</b><small>{{ due.month }}</small></span>
    <span v-if="stampText" class="card-stamp" aria-hidden="true">{{ $t(stampText) }}</span>
  </article>
</template>

<style scoped>
.card {
  position: relative;
  padding: 10px 12px 10px;
  border-radius: var(--r-md);
  background: var(--bg-card);
  box-shadow: var(--shadow-card);
  cursor: pointer;
  user-select: none;
  outline: none;
  transition: background var(--dur-fast) var(--ease), box-shadow var(--dur-fast) var(--ease), transform var(--dur) var(--ease-out);
}
.card:hover { background: var(--bg-card-hover); box-shadow: var(--shadow-card), 0 0 0 1px var(--border-strong); }
.card.focused { box-shadow: 0 0 0 1.5px var(--accent), var(--shadow-card); }
.card.done .card-title { color: var(--text-3); }
.card-head { display: flex; align-items: flex-start; gap: 8px; }
.card-title {
  flex: 1;
  min-width: 0;
  margin: 0;
  font-size: var(--fs-md);
  font-weight: 500;
  line-height: 1.4;
  color: var(--text);
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
  word-break: break-word;
}
.card-check {
  flex: none;
  width: 15px;
  height: 15px;
  margin-top: 1.5px;
  border-radius: 50%;
  border: 1.5px solid var(--text-3);
  display: grid;
  place-items: center;
  color: var(--text-on-accent);
  transition: background var(--dur-fast), border-color var(--dur-fast), transform var(--dur-fast);
}
.card-check:hover { border-color: var(--accent); transform: scale(1.1); }
.card-check.on { background: var(--accent); border-color: var(--accent); }
.card-check.partial { border-color: var(--accent); color: var(--accent); border-style: dashed; }
.card-check.wont { border-color: var(--text-3); color: var(--text-3); border-style: dotted; }
.card-dblock, .card-seals, .card-tag, .card-stub, .card-stamp { display: none; }
.card-avatars { display: flex; flex: none; }
.card-avatars > * + * { margin-left: -5px; }
.card-avatars .validated { box-shadow: 0 0 0 2px var(--green); }
.card-meta { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; align-items: center; }
.chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--r-sm);
  border: 1px solid var(--border);
  color: var(--text-2);
  font-size: 11.5px;
  font-weight: 500;
  white-space: nowrap;
  max-width: 140px;
  overflow: hidden;
  text-overflow: ellipsis;
}
.due-rel { display: none; }
.chip.icon-only { padding: 0 4px; }
.chip.label { border-radius: var(--r-full); }
.chip .dot { width: 7px; height: 7px; border-radius: 50%; flex: none; }
.chip.overdue { color: var(--red); border-color: color-mix(in srgb, var(--red) 30%, transparent); }
.chip.soon { color: var(--orange); }
.chip.complete { color: var(--green); }
@media (pointer: coarse) {
  .card { padding: 12px; }
  .card-check { width: 20px; height: 20px; }
}
</style>
