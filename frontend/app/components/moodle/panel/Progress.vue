<script setup lang="ts">
import { errorMessage } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { useMoodleCourses } from '~/composables/useMoodleCourses'

/** Panneau « Progression » : l'avancement de chaque cours suivi, du moins avancé au plus avancé. */
const props = defineProps<{ ws: string }>()
const emit = defineEmits<{ (e: 'course', id: number): void }>()
const { t } = useI18n()
const mc = useMoodleCourses(toRef(props, 'ws'))
const courses = { isLoading: mc.query.isLoading, error: mc.query.error }
const tracked = computed(() => mc.courses.value.filter((c) => c.progress != null).sort((a, b) => a.progress! - b.progress!))
</script>

<template>
  <div class="mp-list moodle-progress-panel">
    <div v-if="courses.isLoading.value" class="mp-load"><div v-for="i in 4" :key="i" class="skeleton" style="height: 28px" /></div>
    <p v-else-if="courses.error.value" class="mp-err">{{ errorMessage(courses.error.value) }}</p>
    <p v-else-if="!tracked.length" class="mp-empty">{{ t('moodle.board.noProgress') }}</p>
    <button v-for="c in tracked" :key="c.id" class="pr moodle-progress-row" @click="emit('course', c.id)">
      <MoodleCourseBadge :course="c" :size="22" />
      <span class="pr-name truncate">{{ mc.nameOf(c) }}</span>
      <MoodleProgressBar :value="c.progress!" :width="80" />
    </button>
  </div>
</template>

<style scoped>
.pr { width: 100%; display: flex; align-items: center; gap: 10px; padding: 10px 16px; border-top: 1px solid var(--border); text-align: left; color: var(--text); font-size: var(--fs-md); }
.pr:hover { background: var(--bg-hover); }
.pr:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.pr-name { flex: 1; min-width: 0; }
</style>
