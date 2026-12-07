<script setup lang="ts">
import { Maximize2, Replace, EyeOff, Eye, Bot } from 'lucide-vue-next'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { useI18n } from '~/composables/useI18n'
import { type MoodleDeadline } from '~/composables/useMoodle'
import { useMoodleCourses } from '~/composables/useMoodleCourses'
import { useMoodleBoard, PANEL_ICONS, type BoardPanel } from '~/composables/useMoodleBoard'
import { useSendToAssistant } from '~/composables/useAssistantDraft'
import { moodleCourseAttachment } from '~/utils/assistantDraft'

/**
 * Tableau de bord Moodle (GLOSSARY) : les panneaux du membre sur une grille qu'il dispose
 * librement. Chaque changement est enregistré tout de suite.
 */
const props = defineProps<{ ws: string }>()
const emit = defineEmits<{
  (e: 'open', url: string): void
  (e: 'course', id: number): void
  (e: 'conversation', id: number): void
  (e: 'task', d: MoodleDeadline): void
}>()
const { t } = useI18n()
const ws = toRef(props, 'ws')
const { panels, move, patch, remove } = useMoodleBoard(ws)
const mc = useMoodleCourses(ws)
const assistant = useSendToAssistant(ws)
const courseOf = (id?: number) => mc.byId(id)
const folderOf = (id?: string) => mc.folders.value.find((f) => f.id === id)

function titleOf(p: BoardPanel) {
  if (p.title) return p.title
  if (p.kind === 'course' && p.course) { const c = courseOf(p.course); return c ? mc.nameOf(c) : t('moodle.board.kinds.course') }
  if (p.kind === 'folder' && p.folder) return folderOf(p.folder)?.name ?? t('moodle.board.kinds.folder')
  return t(`moodle.board.kinds.${p.kind}`)
}
function menuOf(p: BoardPanel): MenuItem[] {
  if (p.kind === 'course' && p.course) {
    const c = courseOf(p.course)
    return [
      { label: t('ai.send.label'), icon: Bot, onSelect: () => { assistant.send(moodleCourseAttachment(props.ws, { id: p.course!, name: c ? mc.nameOf(c) : String(p.course) })) } },
      { label: t('moodle.board.changeCourse'), icon: Replace, onSelect: () => patch(p.i, { course: undefined }) },
    ]
  }
  if (p.kind === 'folder' && p.folder) return [{ label: t('moodle.board.changeFolder'), icon: Replace, onSelect: () => patch(p.i, { folder: undefined }) }]
  if (p.kind === 'deadlines') {
    const on = !!p.opts?.includeHidden
    return [{ label: t('moodle.board.includeHidden'), icon: on ? Eye : EyeOff, checked: on, onSelect: () => patch(p.i, { opts: { ...p.opts, includeHidden: !on } }) }]
  }
  return []
}
</script>

<template>
  <AppPanelGrid class="mb moodle-board" :items="panels" @change="move">
    <template #default="{ item: p, stacked }">
      <AppGridPanel
        :title="titleOf(p)"
        :icon="PANEL_ICONS[p.kind]"
        :fixed="stacked"
        renamable
        :menu="menuOf(p)"
        @rename="(title) => patch(p.i, { title: title ?? undefined })"
        @remove="remove(p.i)"
      >
        <template v-if="p.kind === 'course' && p.course" #actions>
          <UiTooltip :text="t('moodle.board.openCourse')"><UiButton size="xs" variant="ghost" :icon="Maximize2" :aria-label="t('moodle.board.openCourse')" @click="emit('course', p.course)" /></UiTooltip>
        </template>
        <MoodlePanelDeadlines v-if="p.kind === 'deadlines'" :ws="ws" :include-hidden="!!p.opts?.includeHidden" @open="emit('open', $event)" @task="emit('task', $event)" />
        <MoodlePanelCourses v-else-if="p.kind === 'courses'" :ws="ws" :opts="p.opts" @opts="patch(p.i, { opts: $event })" @course="emit('course', $event)" />
        <MoodlePanelMessages v-else-if="p.kind === 'messages'" :ws="ws" @conversation="emit('conversation', $event)" />
        <MoodlePanelNotifications v-else-if="p.kind === 'notifications'" :ws="ws" @open="emit('open', $event)" />
        <MoodlePanelProgress v-else-if="p.kind === 'progress'" :ws="ws" @course="emit('course', $event)" />
        <MoodlePanelGrades v-else-if="p.kind === 'grades'" :ws="ws" @course="emit('course', $event)" />
        <template v-else-if="p.kind === 'folder'">
          <MoodlePanelCourses v-if="p.folder && folderOf(p.folder)" :ws="ws" :opts="p.opts" :folder="p.folder" @opts="patch(p.i, { opts: $event })" @course="emit('course', $event)" />
          <div v-else class="mb-pick">
            <p class="mp-small">{{ mc.folders.value.length ? t('moodle.board.pickFolder') : t('moodle.board.noFolder') }}</p>
            <button v-for="f in mc.folders.value" :key="f.id" class="mb-course" @click="patch(p.i, { folder: f.id })"><span class="truncate">{{ mc.pathOf(f.id) }}</span></button>
          </div>
        </template>
        <template v-else-if="p.kind === 'course'">
          <MoodleCourse v-if="p.course" :ws="ws" :course-id="p.course" :course="courseOf(p.course)" embedded @open="emit('open', $event)" />
          <div v-else class="mb-pick">
            <p class="mp-small">{{ t('moodle.board.pickCourse') }}</p>
            <button v-for="c in mc.courses.value" :key="c.id" class="mb-course" @click="patch(p.i, { course: c.id })">
              <MoodleCourseBadge :course="c" :size="24" /><span class="truncate">{{ mc.nameOf(c) }}</span>
            </button>
          </div>
        </template>
      </AppGridPanel>
    </template>
  </AppPanelGrid>
</template>

<style scoped>
/* Panneaux Moodle : lignes fines pleine largeur (16px), états vides sobres. */
.mb :deep(.mp-list) { margin: 0 -12px -10px; }
.mb :deep(.mp-load) { display: grid; gap: 8px; padding: 4px 16px 10px; }
.mb :deep(.mp-empty) { margin: 0; padding: 14px 16px; border-top: 1px solid var(--border); font-size: var(--fs-md); color: var(--text-3); }
.mb :deep(.mp-err) { margin: 0; padding: 14px 16px; border-top: 1px solid var(--border); color: var(--red); font-size: var(--fs-md); }
.mb :deep(.mp-small) { font-size: var(--fs-sm); color: var(--text-3); margin: 0; padding: 10px 16px; border-top: 1px solid var(--border); }
.mb-pick { display: flex; flex-direction: column; margin: 0 -12px -10px; }
.mb-course { display: flex; align-items: center; gap: 10px; padding: 10px 16px; border-top: 1px solid var(--border); text-align: left; color: var(--text); font-size: var(--fs-md); }
.mb-course:hover { background: var(--bg-hover); }
.mb-course:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
</style>
