<script setup lang="ts" generic="T extends GridBox">
import type { ComponentPublicInstance } from 'vue'
import { GridLayout, GridItem } from 'grid-layout-plus'
import { useElementSize } from '@vueuse/core'
import { GRID_COLS, type GridBox, type GridLimits } from '~/composables/usePanelGrid'

/**
 * Grille de panneaux (12 colonnes) : on déplace un panneau par son en-tête (`.pg-handle`),
 * on le redimensionne par le coin ; les autres se poussent. Chaque changement terminé est
 * signalé par `change` (enregistrement automatique côté parent). Quand la place manque,
 * les panneaux s'empilent dans l'ordre de lecture, sans modifier la disposition.
 */
const props = withDefaults(defineProps<{
  items: T[]
  rowHeight?: number
  gap?: number
  minW?: number
  minH?: number
  /** Disposition verrouillée : les panneaux ne se déplacent ni ne se redimensionnent. */
  locked?: boolean
  /** Largeur (px) en dessous de laquelle les panneaux s'empilent. */
  stackBelow?: number
}>(), { rowHeight: 28, gap: 14, minW: 3, minH: 4, stackBelow: 720 })
const emit = defineEmits<{ (e: 'change', boxes: GridBox[]): void }>()
defineSlots<{ default(p: { item: T; stacked: boolean }): any }>()

const el = ref<HTMLElement | null>(null)
const { width } = useElementSize(el)
const stacked = computed(() => width.value > 0 && width.value < props.stackBelow)

// Copie locale : la grille modifie les positions en place pendant le glissement.
const layout = ref<GridBox[]>([])
const grid = ref<InstanceType<typeof GridLayout> | null>(null)
const byId = computed(() => new Map(props.items.map((x) => [x.i, x])))
const lim = (i: string) => (byId.value.get(i) ?? {}) as GridLimits
// Hauteur mesurée des panneaux `autoH` (en lignes) : elle remplace la hauteur enregistrée, sans être enregistrée.
const autoRows = reactive(new Map<string, number>())
watch(() => props.items, (v) => {
  layout.value = v.map(({ i, x, y, w, h }) => ({ i, x, y, w, h: (lim(i).autoH && autoRows.get(i)) || h }))
}, { immediate: true, deep: true })
const rowsFor = (px: number) => Math.max(1, Math.ceil((px + props.gap - 2) / (props.rowHeight + props.gap)))
/**
 * Hauteur naturelle d'un panneau étiré dans sa case : les enfants qui grandissent (flex-grow, ex. le corps
 * d'un AppGridPanel) comptent pour leur contenu, pas pour la place reçue. Ainsi le panneau remplit sa case
 * et la mesure ne dépend pas de la hauteur actuelle de la case.
 */
function natural(el: HTMLElement): number {
  const cs = getComputedStyle(el)
  const pad = parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom) + parseFloat(cs.borderTopWidth) + parseFloat(cs.borderBottomWidth)
  const kids = [...el.children].filter((k): k is HTMLElement => k instanceof HTMLElement && getComputedStyle(k).position !== 'absolute' && k.offsetParent !== null)
  if (!kids.length) return el.offsetHeight
  if (cs.display.includes('flex') && cs.flexDirection.startsWith('column')) {
    const gap = (parseFloat(cs.rowGap) || 0) * (kids.length - 1)
    return pad + gap + kids.reduce((sum, k) => {
      const ks = getComputedStyle(k)
      const m = parseFloat(ks.marginTop) + parseFloat(ks.marginBottom)
      return sum + m + (parseFloat(ks.flexGrow) > 0 ? natural(k) : k.offsetHeight)
    }, 0)
  }
  if (cs.display.includes('flex')) return pad + Math.max(...kids.map((k) => natural(k)))
  const top = Math.min(...kids.map((k) => k.getBoundingClientRect().top - parseFloat(getComputedStyle(k).marginTop)))
  const bottom = Math.max(...kids.map((k) => k.getBoundingClientRect().bottom + parseFloat(getComputedStyle(k).marginBottom)))
  return pad + bottom - top
}
const fitEls = new Set<HTMLElement>()
/** Mesure un panneau `autoH` ; vrai si sa hauteur (en lignes) a changé. */
function measureFit(el: HTMLElement): boolean {
  const i = el.dataset.pgAuto
  if (!i || !el.isConnected) return false
  const n = rowsFor(natural(el))
  autoRows.set(i, n)
  const b = layout.value.find((x) => x.i === i)
  if (!b || b.h === n) return false
  b.h = n
  return true
}
let fitFrame = 0
const scheduleFit = () => {
  cancelAnimationFrame(fitFrame)
  fitFrame = requestAnimationFrame(() => {
    let changed = false
    fitEls.forEach((el) => { if (measureFit(el)) changed = true })
    // La grille ne recompacte que si le tableau change d'identité ou de longueur : une hauteur modifiée
    // en place laisserait le panneau grandir sous ses voisins sans les repousser. On recompacte donc ici.
    if (changed) grid.value?.layoutUpdate()
  })
}
// Largeur (retours à la ligne) et contenu (cours qui commence, documents) changent la hauteur naturelle.
const fitObserver = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(scheduleFit)
const fitMutations = typeof MutationObserver === 'undefined' ? null : new MutationObserver(scheduleFit)
function observeFit(el: Element | ComponentPublicInstance | null) {
  if (!(el instanceof HTMLElement) || fitEls.has(el)) return
  fitEls.add(el)
  fitObserver?.observe(el)
  fitMutations?.observe(el, { childList: true, subtree: true, characterData: true })
  scheduleFit()
}
onBeforeUnmount(() => { fitObserver?.disconnect(); fitMutations?.disconnect(); cancelAnimationFrame(fitFrame) })

const key = (b: GridBox[]) => b.map(({ i, x, y, w, h }) => `${i}:${x},${y},${w},${h}`).sort().join('|')
// Seuls un déplacement ou un redimensionnement du membre s'enregistrent : la grille se
// compacte d'elle-même à l'affichage, sans que cela devienne une disposition choisie.
let touched = false
function onUpdated() {
  if (!touched) return
  touched = false
  const boxes = layout.value.map(({ i, x, y, w, h }) => ({ i, x, y, w, h }))
  if (key(boxes) !== key(props.items)) emit('change', boxes)
}

const reading = computed(() => [...props.items].sort((a, b) => a.y - b.y || a.x - b.x))
const px = (h: number) => `${h * props.rowHeight + (h - 1) * props.gap}px`
</script>

<template>
  <div ref="el" class="pg" :style="{ '--pg-gap': `${gap}px` }">
    <div v-if="stacked" class="pg-stack">
      <div v-for="it in reading" :key="it.i" class="pg-cell" :style="{ maxHeight: lim(it.i).fit ? undefined : px(it.h) }">
        <slot :item="it" :stacked="true" />
      </div>
    </div>
    <GridLayout
      v-else-if="width > 0"
      ref="grid"
      v-model:layout="layout"
      :col-num="GRID_COLS"
      :row-height="rowHeight"
      :margin="[gap, gap]"
      :is-draggable="!locked"
      :is-resizable="!locked"
      :vertical-compact="true"
      :use-css-transforms="true"
      class="pg-grid"
      @layout-updated="onUpdated"
    >
      <GridItem
        v-for="b in layout"
        :key="b.i"
        :i="b.i" :x="b.x" :y="b.y" :w="b.w" :h="b.h"
        :min-w="lim(b.i).minW ?? minW" :min-h="lim(b.i).autoH ? b.h : lim(b.i).minH ?? minH" :max-h="lim(b.i).autoH ? b.h : lim(b.i).maxH ?? Infinity"
        drag-allow-from=".pg-handle"
        drag-ignore-from="button, a, input, textarea, select, [contenteditable]"
        class="pg-cell"
        @move="touched = true"
        @resize="touched = true"
      >
        <div v-if="byId.get(b.i) && lim(b.i).autoH" :ref="observeFit" :data-pg-auto="b.i" class="pg-auto"><slot :item="byId.get(b.i)!" :stacked="!!locked" /></div>
        <slot v-else-if="byId.get(b.i)" :item="byId.get(b.i)!" :stacked="!!locked" />
      </GridItem>
    </GridLayout>
  </div>
</template>

<style scoped>
.pg { min-width: 0; }
.pg-stack { display: flex; flex-direction: column; gap: var(--pg-gap); }
.pg-cell { min-width: 0; display: flex; }
.pg-cell > :deep(*) { flex: 1; min-width: 0; }
/* Panneau à hauteur de contenu : il remplit sa case, dont la hauteur suit sa hauteur naturelle. */
.pg-cell > .pg-auto { flex: 1; display: flex; min-width: 0; }
.pg-auto > :deep(*) { flex: 1; min-width: 0; }
.pg-grid {
  margin: calc(var(--pg-gap) * -1);
  --vgl-placeholder-bg: var(--accent);
  --vgl-placeholder-opacity: 14%;
  --vgl-resizer-size: 14px;
  --vgl-resizer-border-color: var(--text-2);
  --vgl-resizer-border-width: 2px;
  --vgl-item-resizing-opacity: 85%;
}
.pg-grid :deep(.vgl-item--placeholder) { border-radius: var(--r-md); }
.pg-grid :deep(.vgl-item__resizer) { opacity: 0; transition: opacity var(--dur-fast); right: 3px; bottom: 3px; }
.pg-grid :deep(.vgl-item:hover .vgl-item__resizer), .pg-grid :deep(.vgl-item--resizing .vgl-item__resizer) { opacity: 0.7; }
.pg-grid :deep(.vgl-item--dragging) { box-shadow: var(--shadow-lg); border-radius: var(--r-md); }
@media (pointer: coarse) { .pg-grid :deep(.vgl-item__resizer) { opacity: 0.6; } }
</style>
