<script setup lang="ts">
import type * as Y from 'yjs'
import { readSource, readTable, setCell, setSource, type SlideElement } from '~/slides/model'
import { slideColor } from '~/slides/render'
import SlideMath from './SlideMath.vue'
import { useI18n } from '~/composables/useI18n'

/**
 * Édition d'un tableau (une zone de saisie par cellule), d'un bloc de code ou d'une formule (texte brut,
 * aperçu en direct). Chaque frappe est écrite dans le texte Yjs partagé en différence : deux personnes qui
 * écrivent dans deux cellules ne s'écrasent pas. L'annulation de Yjs remplace celle du navigateur.
 */
const props = defineProps<{ doc: Y.Doc; slideId: string; el: SlideElement; tick: number }>()
const emit = defineEmits<{ (e: 'done'): void; (e: 'undo'): void; (e: 'redo'): void; (e: 'cell', c: { row: string; col: string } | null): void }>()
const { t } = useI18n()
const root = ref<HTMLElement | null>(null)
const table = computed(() => { void props.tick; return props.el.type === 'table' ? readTable(props.doc, props.slideId, props.el.id) : null })
const source = computed(() => { void props.tick; return readSource(props.doc, props.slideId, props.el.id) })
const num = (k: string, d: number) => (typeof props.el.props[k] === 'number' ? (props.el.props[k] as number) : d)
const header = computed(() => props.el.props.header !== false)

function onSource(e: Event) { setSource(props.doc, props.slideId, props.el.id, (e.target as HTMLTextAreaElement).value) }
function onCell(r: string, c: string, e: Event) { setCell(props.doc, props.slideId, props.el.id, r, c, (e.target as HTMLInputElement).value) }
function onKey(e: KeyboardEvent) {
  const mod = e.ctrlKey || e.metaKey
  const k = e.key.toLowerCase()
  if (mod && (k === 'z' || k === 'y')) {
    e.preventDefault()
    if (k === 'y' || e.shiftKey) emit('redo'); else emit('undo')
    return
  }
  e.stopPropagation()
  if (e.key === 'Escape') { e.preventDefault(); emit('done') }
  if (e.key === 'Enter' && mod) { e.preventDefault(); emit('done') }
  if (e.key === 'Tab' && props.el.type === 'code') {
    e.preventDefault()
    const ta = e.target as HTMLTextAreaElement
    const { selectionStart: a, selectionEnd: b } = ta
    ta.setRangeText('  ', a, b, 'end')
    setSource(props.doc, props.slideId, props.el.id, ta.value)
  }
}
function onFocusOut(e: FocusEvent) {
  const to = e.relatedTarget as HTMLElement | null
  if (to && (root.value?.contains(to) || to.closest('[data-slides-props]'))) return
  emit('done')
}
onMounted(() => (root.value?.querySelector('input, textarea') as HTMLElement | null)?.focus())
onBeforeUnmount(() => emit('cell', null))
</script>

<template>
  <div ref="root" class="ee" @keydown="onKey" @focusout="onFocusOut" @pointerdown.stop>
    <table v-if="table" class="ee-table" :style="{ fontSize: `${num('fontSize', 32)}px`, color: slideColor(el.props.color, 'var(--text)') }" :aria-label="t('slides.blocks.tableEdit')">
      <tbody>
        <tr v-for="(row, ri) in table.cells" :key="table.rowIds[ri]" :style="{ height: `${100 / table.rowIds.length}%` }">
          <td v-for="(cell, ci) in row" :key="table.colIds[ci]" :class="{ head: ri === 0 && header }">
            <input
              type="text" :value="cell" :maxlength="500" :aria-label="t('slides.blocks.cell', { row: ri + 1, col: ci + 1 })" :data-cell="`${ri}:${ci}`"
              @input="onCell(table.rowIds[ri]!, table.colIds[ci]!, $event)" @focus="emit('cell', { row: table.rowIds[ri]!, col: table.colIds[ci]! })"
            />
          </td>
        </tr>
      </tbody>
    </table>
    <template v-else>
      <textarea
        class="ee-src" :class="{ code: el.type === 'code' }" :value="source" spellcheck="false" :aria-label="t(el.type === 'code' ? 'slides.blocks.codeEdit' : 'slides.blocks.mathEdit')"
        :placeholder="el.type === 'code' ? t('slides.blocks.codePlaceholder') : '\\int_0^1 x^2\\,dx'" :style="{ fontSize: `${el.type === 'code' ? num('fontSize', 28) : 32}px` }" @input="onSource"
      />
      <div v-if="el.type === 'math'" class="ee-prev"><SlideMath :source="source" :font-size="num('fontSize', 56)" :color="slideColor(el.props.color, 'var(--text)')" /></div>
    </template>
  </div>
</template>

<style scoped>
.ee { width: 100%; height: 100%; display: flex; flex-direction: column; outline: 2px solid var(--ui-accent, var(--accent)); outline-offset: 0; background: var(--bg-elevated); color: var(--text); cursor: text; }
.ee-table { width: 100%; height: 100%; border-collapse: collapse; table-layout: fixed; }
.ee-table td { border: 2px solid var(--border-strong); padding: 0; }
.ee-table td.head { background: var(--bg-code); }
.ee-table input { width: 100%; height: 100%; box-sizing: border-box; padding: 0.25em 0.5em; border: 0; outline: 0; background: transparent; color: inherit; font: inherit; }
.ee-table td.head input { font-weight: 600; }
.ee-table input:focus { box-shadow: inset 0 0 0 3px var(--ui-accent, var(--accent)); }
.ee-src { flex: 1; min-height: 0; width: 100%; box-sizing: border-box; resize: none; padding: 0.6em 0.8em; border: 0; outline: 0; background: var(--bg-code); color: var(--text); font-family: var(--font-mono); line-height: 1.45; }
.ee-src.code { white-space: pre; overflow: auto; }
.ee-prev { flex: 1; min-height: 0; border-top: 2px solid var(--border-strong); }
</style>
