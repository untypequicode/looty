<script setup lang="ts">
import type * as Y from 'yjs'
import { computed } from 'vue'
import { readSlide, slideIds, slideSize } from '~/slides/model'
import { stepsOf } from '~/slides/present'
import { NOTES_H, PRINT_W, pageCss, printHeight, printPlan } from '~/slides/printPlan'
import { useI18n } from '~/composables/useI18n'
import PresentSlide from './PresentSlide.vue'

/**
 * Version imprimable (issues #303, #534) : toutes les diapositives entièrement révélées, une par page à
 * l'échelle exacte (1280 px de large, format du document), avec en option les notes de l'intervenant
 * sous chaque diapositive. Couleurs de fond et polices sont imprimées telles qu'à l'écran.
 */
const props = defineProps<{ doc: Y.Doc; notes?: boolean }>()
const { t } = useI18n()
const ids = slideIds(props.doc)
const steps = stepsOf(props.doc)
const size = slideSize(props.doc)
const withNotes = computed(() => !!props.notes)
const pages = computed(() => printPlan(ids.map((id) => ({ id, notes: withNotes.value ? (readSlide(props.doc, id)?.notes ?? '') : '' })), withNotes.value))
const pageStyle = computed(() => pageCss(size, withNotes.value))
const slideH = printHeight(size)
</script>

<template>
  <div class="pp-root" aria-hidden="true" :data-pages="pages.length" :data-notes="withNotes ? 'true' : 'false'">
    <component :is="'style'">{{ pageStyle }}</component>
    <div v-for="p in pages" :key="`${p.slideId}-${p.part}`" class="pp-page" :style="{ height: `${slideH + (withNotes ? NOTES_H : 0)}px` }">
      <div class="pp-slide" :style="{ width: `${PRINT_W}px`, height: `${slideH}px` }">
        <PresentSlide :doc="doc" :slide-id="p.slideId" :tick="0" :step="steps[p.index] ?? 0" />
      </div>
      <div v-if="withNotes" class="pp-notes" :style="{ height: `${NOTES_H}px` }">
        <p class="pp-notes-head">{{ t('present.printSlideOf', { n: p.index + 1, total: ids.length }) }}<template v-if="p.parts > 1"> · {{ t('present.printPart', { n: p.part, total: p.parts }) }}</template></p>
        <p v-if="p.notes" class="pp-notes-body">{{ p.notes }}</p>
        <p v-else class="pp-notes-empty">{{ t('present.printNoNotes') }}</p>
      </div>
    </div>
  </div>
</template>

<style>
.pp-root { position: fixed; left: -100000px; top: 0; width: 1280px; print-color-adjust: exact; -webkit-print-color-adjust: exact; }
.pp-page { width: 1280px; overflow: hidden; box-sizing: border-box; break-inside: avoid; }
.pp-page:not(:last-child) { break-after: page; page-break-after: always; }
.pp-slide { overflow: hidden; position: relative; }
.pp-notes { box-sizing: border-box; padding: 20px 40px; overflow: hidden; background: var(--bg); color: var(--text); border-top: 2px solid var(--border-strong); font-family: var(--font-body, inherit); }
.pp-notes p { margin: 0; }
.pp-notes-head { font-size: 16px; line-height: 24px; color: var(--text-2); margin-bottom: 4px !important; }
.pp-notes-body { font-size: 20px; line-height: 28px; white-space: pre-wrap; overflow-wrap: anywhere; }
.pp-notes-empty { font-size: 20px; line-height: 28px; color: var(--text-2); font-style: italic; }
@media print {
  html:has(.pp-root) body > *:not(.pp-root):not(.ps) { display: none !important; }
  html:has(.pp-root), html:has(.pp-root) body { background: white; margin: 0; padding: 0; height: auto; overflow: visible; }
  .pp-root { position: static; width: 1280px; }
  .pp-root * { print-color-adjust: exact; -webkit-print-color-adjust: exact; }
}
</style>
