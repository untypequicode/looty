<script setup lang="ts">
import { tabKeyLabel, tabMod } from '~/composables/useTabs'
import { useUi } from '~/composables/useUi'
import { useI18n } from '~/composables/useI18n'

const { shortcutsOpen } = useUi()
const { t } = useI18n()

const sections = computed(() => [
  {
    title: t('shortcuts.general'),
    items: [
      { keys: ['mod', 'K'], label: t('shortcuts.commandPalette') },
      { keys: ['C'], label: t('task.new') },
      { keys: ['['], label: t('nav.collapseSidebar') },
      { keys: ['?'], label: t('nav.shortcuts') },
      { keys: tabKeyLabel('T'), label: t('tabs.new') },
      { keys: tabKeyLabel('W'), label: t('tabs.close') },
      { keys: [...tabKeyLabel('shift'), 'T'], label: t('tabs.reopen') },
      { keys: tabKeyLabel(tabMod === 'mod' ? 'Tab' : 'PgDn'), label: t('tabs.next') },
      { keys: tabKeyLabel('1–9'), label: t('tabs.switchTo') },
      { keys: ['mod', 'alt', 'N'], label: t('notepad.open') },
      { keys: ['mod', 'shift', 'E'], label: t('readMode.toRead') + ' / ' + t('readMode.edit').toLowerCase() },
    ],
  },
  {
    title: t('shortcuts.navigation'),
    items: [
      { keys: ['G', 'H'], label: t('nav.home') },
      { keys: ['G', 'I'], label: t('nav.inbox') },
      { keys: ['G', 'M'], label: t('nav.myTasks') },
      { keys: ['G', 'D'], label: t('nav.allDocs') },
      { keys: ['G', 'C'], label: t('calendar.title') },
      { keys: ['G', 'E'], label: t('nav.mail') },
      { keys: ['G', 'P'], label: t('projects.title') },
      { keys: ['G', 'S'], label: t('nav.settings') },
    ],
  },
  {
    title: t('shortcuts.lists'),
    items: [
      { keys: ['J'], label: t('shortcuts.nextRow') },
      { keys: ['K'], label: t('shortcuts.prevRow') },
      { keys: ['enter'], label: t('common.open') },
      { keys: ['X'], label: t('shortcuts.listToggle') },
      { keys: ['shift', 'X'], label: t('shortcuts.listAllRead') },
      { keys: ['F'], label: t('shortcuts.listFilter') },
      { keys: ['S'], label: t('shortcuts.listFavorite') },
    ],
  },
  {
    title: t('shortcuts.board'),
    items: [
      { keys: ['J'], label: t('shortcuts.nextTask') },
      { keys: ['K'], label: t('shortcuts.prevTask') },
      { keys: ['H'], label: t('shortcuts.prevColumn') },
      { keys: ['L'], label: t('shortcuts.nextColumn') },
      { keys: ['enter'], label: t('shortcuts.openTask') },
      { keys: ['X'], label: t('shortcuts.toggleDone') },
      { keys: ['A'], label: t('shortcuts.assign') },
      { keys: ['P'], label: t('shortcuts.priority') },
      { keys: ['S'], label: t('task.changeStatus') },
      { keys: ['D'], label: t('task.dueDate') },
      { keys: ['shift', 'L'], label: t('task.addLabels') },
      { keys: ['shift', '←', '→'], label: t('shortcuts.shiftColumn') },
      { keys: ['F'], label: t('shortcuts.filter') },
      { keys: ['B'], label: t('github.copyBranchHint') },
    ],
  },
  {
    title: t('shortcuts.editor'),
    items: [
      { keys: ['/'], label: t('shortcuts.blockMenu') },
      { keys: ['mod', 'B'], label: t('editor.bold') },
      { keys: ['mod', 'I'], label: t('editor.italic') },
      { keys: ['mod', 'K'], label: t('editor.link') },
      { keys: ['mod', 'F'], label: t('shortcuts.findInPage') },
      { keys: ['alt', 'shift', '↑'], label: t('shortcuts.moveBlockUp') },
    ],
  },
  {
    title: t('shortcuts.slides'),
    items: [
      { keys: ['mod', 'C'], label: t('shortcuts.slidesCopy') },
      { keys: ['mod', 'X'], label: t('shortcuts.slidesCut') },
      { keys: ['mod', 'V'], label: t('shortcuts.slidesPaste') },
      { keys: ['mod', 'D'], label: t('slides.duplicate') },
      { keys: ['mod', 'A'], label: t('shortcuts.slidesSelectAll') },
      { keys: ['Tab'], label: t('shortcuts.slidesNext') },
      { keys: ['shift', 'Tab'], label: t('shortcuts.slidesPrev') },
      { keys: ['enter'], label: t('shortcuts.slidesEdit') },
      { keys: ['esc'], label: t('shortcuts.slidesClear') },
      { keys: ['←', '→', '↑', '↓'], label: t('shortcuts.slidesNudge1') },
      { keys: ['shift', '←', '→', '↑', '↓'], label: t('shortcuts.slidesNudge10') },
      { keys: ['mod', 'G'], label: t('slides.group') },
      { keys: ['mod', 'shift', 'G'], label: t('slides.ungroup') },
      { keys: ['mod', ']'], label: t('slides.forward') },
      { keys: ['mod', '['], label: t('slides.backward') },
      { keys: ['mod', 'shift', ']'], label: t('slides.toFront') },
      { keys: ['mod', 'shift', '['], label: t('slides.toBack') },
      { keys: ['alt', 'shift', '←'], label: t('slides.alignLeft') },
      { keys: ['alt', 'shift', '→'], label: t('slides.alignRight') },
      { keys: ['alt', 'shift', '↑'], label: t('slides.alignTop') },
      { keys: ['alt', 'shift', '↓'], label: t('slides.alignBottom') },
      { keys: ['alt', 'shift', 'H'], label: t('slides.alignCenter') },
      { keys: ['alt', 'shift', 'V'], label: t('slides.alignMiddle') },
      { keys: ['mod', 'Z'], label: t('slides.undo') },
      { keys: ['mod', 'shift', 'Z'], label: t('slides.redo') },
      { keys: ['PgUp', 'PgDn'], label: t('shortcuts.slidesSlide') },
    ],
  },
])
</script>

<template>
  <UiDialog v-model:open="shortcutsOpen" :title="t('nav.shortcuts')" :width="640">
    <div class="sc-grid">
      <section v-for="s in sections" :key="s.title">
        <h3 class="sc-title">{{ s.title }}</h3>
        <div v-for="i in s.items" :key="i.label" class="sc-row">
          <span>{{ i.label }}</span>
          <UiKbd :keys="i.keys" />
        </div>
      </section>
    </div>
  </UiDialog>
</template>

<style scoped>
.sc-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 20px 28px; }
.sc-title { margin: 0 0 4px; font-family: var(--font-display); font-size: var(--fs-lg, 15px); color: var(--text); font-weight: 600; }
.sc-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 36px; padding: 4px 0; line-height: 1.3; font-size: var(--fs-md); border-bottom: 1px solid var(--border); }
</style>
