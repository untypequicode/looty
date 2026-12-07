<script setup lang="ts">
import { GraduationCap, ChevronRight } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api, errorMessage } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import type { MoodleCourseGrades } from '~/composables/useMoodle'

/** Carnet de notes d'un cours Moodle, lu à la demande (replié par défaut). */
const props = defineProps<{ ws: string; courseId: number }>()
const { t, formatDate } = useI18n()
const open = ref(false)
const { data, isLoading, error } = useQuery({
  queryKey: computed(() => ['moodle', props.ws, 'grades', props.courseId]),
  queryFn: () => api<MoodleCourseGrades>(`/api/workspaces/${props.ws}/moodle/courses/${props.courseId}/grades`, { silent: true }),
  enabled: open,
  staleTime: 120_000,
  retry: false,
})
const outOf = (i: { min: number | null; max: number | null }) => (i.max != null ? ` / ${Number(i.max).toLocaleString()}` : '')
</script>

<template>
  <section class="mc-sec cg moodle-grades">
    <button class="cg-head" :aria-expanded="open" @click="open = !open">
      <GraduationCap :size="16" class="cg-ic" />
      <span class="cg-title">{{ t('moodle.grades.title') }}</span>
      <b v-if="data?.total?.grade" class="cg-total">{{ data.total.grade }}{{ outOf(data.total) }}</b>
      <ChevronRight :size="15" class="cg-chev" :class="{ open }" />
    </button>
    <div v-if="open" class="cg-body">
      <div v-if="isLoading" class="cg-load"><div v-for="i in 3" :key="i" class="skeleton" style="height: 24px" /></div>
      <p v-else-if="error" class="cg-msg cg-err">{{ errorMessage(error) }}</p>
      <p v-else-if="!data?.items.some((i) => i.grade)" class="cg-msg">{{ t('moodle.grades.noneInCourse') }}</p>
      <template v-else>
        <div v-for="i in data!.items" :key="i.id" class="cg-item" :class="{ cat: i.type === 'category' }">
          <div class="cg-row">
            <span class="cg-name truncate">{{ i.name ?? t('moodle.grades.untitled') }}</span>
            <span v-if="i.graded_at" class="cg-date">{{ formatDate(i.graded_at) }}</span>
            <span v-if="i.percentage" class="cg-pct">{{ i.percentage }}</span>
            <b class="cg-grade">{{ i.grade ?? '–' }}<span v-if="i.grade" class="cg-max">{{ outOf(i) }}</span></b>
          </div>
          <!-- eslint-disable-next-line vue/no-v-html : HTML nettoyé côté serveur -->
          <div v-if="i.feedback" class="cg-feedback" v-html="i.feedback" />
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.mc-sec.cg { padding: 0; overflow: hidden; }
.cg-head { display: flex; align-items: center; gap: 8px; width: 100%; padding: 12px 16px; text-align: left; }
.cg-head:hover { background: var(--bg-hover); }
.cg-head:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.cg-ic { color: var(--text-2); flex: none; }
.cg-title { flex: 1; font-family: var(--font-display); font-size: 16px; font-weight: 600; }
.cg-total { font-family: var(--font-mono); font-size: var(--fs-md); font-weight: 600; font-variant-numeric: tabular-nums; }
.cg-chev { color: var(--text-3); transition: transform var(--dur-fast); }
.cg-chev.open { transform: rotate(90deg); }
.cg-load { display: grid; gap: 8px; padding: 4px 16px 12px; }
.cg-msg { margin: 0; padding: 12px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); color: var(--text-3); }
.cg-err { color: var(--red); }
.cg-item { padding: 10px 16px; border-top: 1px solid var(--border); }
.cg-item.cat .cg-name { font-weight: 600; }
.cg-row { display: flex; align-items: center; gap: 12px; font-size: var(--fs-md); }
.cg-name { flex: 1; min-width: 0; }
.cg-date, .cg-pct { font-family: var(--font-mono); color: var(--text-2); font-size: var(--fs-sm); white-space: nowrap; }
.cg-grade { font-family: var(--font-mono); font-variant-numeric: tabular-nums; min-width: 64px; text-align: right; }
.cg-max { color: var(--text-2); font-weight: 400; }
.cg-feedback { margin-top: 4px; font-size: var(--fs-sm); color: var(--text-2); }
.cg-feedback :deep(p) { margin: 0; }
@media (prefers-reduced-motion: reduce) { .cg-chev { transition: none; } }
</style>
