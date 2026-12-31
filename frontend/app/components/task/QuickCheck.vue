<script setup lang="ts">
import { CheckCircle2, Circle } from 'lucide-vue-next'
import type { MyTask } from '~/types'
import { useQuickTask } from '~/composables/useQuickTask'
import { useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'

/** Case d'une ligne « ma tâche » ; vide si la personne ne peut pas valider. La ligne est un lien : le clic n'y va pas. */
defineProps<{ task: MyTask }>()
const { t } = useI18n()
const { canCheck, isDone, check } = useQuickTask(useWorkspace().wsId)
</script>

<template>
  <button v-if="canCheck(task)" type="button" class="qc" :class="{ on: isDone(task) }" :aria-label="`${isDone(task) ? t('task.reopen') : t('task.markDone')} : ${task.title}`" @click.prevent.stop="check(task, $event.currentTarget as Element)">
    <CheckCircle2 v-if="isDone(task)" :size="16" />
    <Circle v-else :size="16" />
  </button>
  <span v-else class="qc" aria-hidden="true" />
</template>

<style scoped>
.qc { position: relative; width: 22px; height: 22px; margin-block: -3px; display: grid; place-items: center; flex: none; border-radius: 50%; color: var(--text-3); }
button.qc:hover { color: var(--accent); }
button.qc:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.qc.on { color: var(--accent); }
/* Cible tactile plus large que l'icône. */
@media (pointer: coarse) { button.qc::after { content: ''; position: absolute; inset: -9px; } }
</style>
