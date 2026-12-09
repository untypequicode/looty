<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from '~/composables/useI18n'
import { cropBox, moveEdge, readCrop, type CropSide, type Insets } from '~/slides/imageEdit'
import type { Box } from '~/slides/geometry'
import type { SlideElement } from '~/slides/model'

/**
 * Mode recadrage d'une image (#502), dessiné dans le repère logique de la diapositive : l'image entière
 * apparaît estompée autour de la fenêtre conservée, dont les huit poignées se tirent à la souris ou se
 * déplacent au clavier (flèches : 1 %, Maj + flèches : 5 %). Entrée ou Échap termine. Rien n'est écrit
 * dans le fichier : `change` porte les marges et la nouvelle boîte de l'élément.
 */
const props = defineProps<{ el: SlideElement; src: string; scale: number }>()
const emit = defineEmits<{ (e: 'change', v: { crop: Insets; box: Box }): void; (e: 'done'): void }>()
const { t } = useI18n()

type H = 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w'
const HANDLES: readonly H[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w']
const SIDES: Record<H, CropSide[]> = { nw: ['T', 'L'], n: ['T'], ne: ['T', 'R'], e: ['R'], se: ['B', 'R'], s: ['B'], sw: ['B', 'L'], w: ['L'] }
const CURSOR: Record<H, string> = { nw: 'nwse-resize', se: 'nwse-resize', ne: 'nesw-resize', sw: 'nesw-resize', n: 'ns-resize', s: 'ns-resize', e: 'ew-resize', w: 'ew-resize' }

const crop = computed(() => readCrop(props.el.props))
const vw = computed(() => 1 - crop.value.L - crop.value.R)
const vh = computed(() => 1 - crop.value.T - crop.value.B)
/** Taille de l'image entière et position de son coin, dans le repère de l'élément. */
const full = computed(() => {
  const W = props.el.w / vw.value
  const H_ = props.el.h / vh.value
  return { W, H: H_, x: -crop.value.L * W, y: -crop.value.T * H_ }
})
const hs = computed(() => 14 / Math.max(0.1, props.scale))
const hpos = (h: H) => {
  const x = h.includes('w') ? 0 : h.includes('e') ? props.el.w : props.el.w / 2
  const y = h.includes('n') ? 0 : h.includes('s') ? props.el.h : props.el.h / 2
  return { left: `${x - hs.value / 2}px`, top: `${y - hs.value / 2}px`, width: `${hs.value}px`, height: `${hs.value}px`, cursor: CURSOR[h] }
}

const root = ref<HTMLElement | null>(null)
onMounted(() => root.value?.focus({ preventScroll: true }))

const pct = (n: number) => Math.round(n * 100)
const status = computed(() => t('slides.imageEdit.cropStatus', { top: pct(crop.value.T), right: pct(crop.value.R), bottom: pct(crop.value.B), left: pct(crop.value.L) }))

/**
 * Dernier état envoyé : les touches répétées arrivent avant que les propriétés reviennent du document,
 * on repart donc de ce qu'on vient d'écrire. Oublié dès que le document a rattrapé.
 */
let live: { crop: Insets; box: Box } | null = null
watch(crop, (c) => { if (live && (['T', 'R', 'B', 'L'] as const).every((s) => Math.abs(c[s] - live!.crop[s]) < 0.001)) live = null })
const cropNow = (): Insets => live?.crop ?? crop.value
function apply(to: Insets, from: Insets, box: Box) {
  const next = cropBox(box, from, to)
  live = { crop: to, box: next }
  emit('change', { crop: to, box: next })
}
const boxNow = (): Box => live?.box ?? { x: props.el.x, y: props.el.y, w: props.el.w, h: props.el.h, rotation: props.el.rotation }

// --- Souris et toucher ---
let drag: { handle: H; px: number; py: number; from: Insets; box: Box; W: number; H: number } | null = null
function down(e: PointerEvent, handle: H) {
  if (e.button !== 0) return
  e.stopPropagation()
  e.preventDefault()
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  drag = { handle, px: e.clientX, py: e.clientY, from: cropNow(), box: boxNow(), W: full.value.W, H: full.value.H }
}
function move(e: PointerEvent) {
  if (!drag) return
  e.stopPropagation()
  const k = Math.max(0.1, props.scale)
  const dx = (e.clientX - drag.px) / k
  const dy = (e.clientY - drag.py) / k
  const a = ((drag.box.rotation ?? 0) * Math.PI) / 180
  // Déplacement exprimé dans le repère (tourné) de l'élément.
  const lx = dx * Math.cos(a) + dy * Math.sin(a)
  const ly = -dx * Math.sin(a) + dy * Math.cos(a)
  let c = drag.from
  for (const s of SIDES[drag.handle]) {
    const d = s === 'L' ? lx / drag.W : s === 'R' ? -lx / drag.W : s === 'T' ? ly / drag.H : -ly / drag.H
    c = moveEdge(c, s, d)
  }
  apply(c, drag.from, drag.box)
}
function up(e: PointerEvent) {
  if (!drag) return
  e.stopPropagation()
  drag = null
}

// --- Clavier ---
/** Flèche appuyée -> marge à modifier et sens (+ : le bord entre dans l'image). */
const KEY: Record<string, { side: CropSide; sign: 1 | -1 }[]> = {
  ArrowDown: [{ side: 'T', sign: 1 }, { side: 'B', sign: -1 }],
  ArrowUp: [{ side: 'T', sign: -1 }, { side: 'B', sign: 1 }],
  ArrowRight: [{ side: 'L', sign: 1 }, { side: 'R', sign: -1 }],
  ArrowLeft: [{ side: 'L', sign: -1 }, { side: 'R', sign: 1 }],
}
function key(e: KeyboardEvent, handle: H | null) {
  // Le canevas écoute le clavier de la fenêtre (déplacement, Tab, Suppr) : en mode recadrage, tout reste ici.
  e.stopPropagation()
  if (e.key === 'Enter' || e.key === 'Escape') { e.preventDefault(); emit('done'); return }
  const rule = KEY[e.key]
  if (!rule || !handle) return
  e.preventDefault()
  const step = e.shiftKey ? 0.05 : 0.01
  const from = cropNow()
  let c = from
  for (const r of rule) if (SIDES[handle].includes(r.side)) c = moveEdge(c, r.side, r.sign * step)
  if (c !== from) apply(c, from, boxNow())
}
</script>

<template>
  <div
    ref="root" class="crop" data-image-crop tabindex="-1" role="group" :aria-label="t('slides.imageEdit.cropLabel')" :aria-describedby="`crop-hint-${el.id}`"
    :style="{ left: `${el.x}px`, top: `${el.y}px`, width: `${el.w}px`, height: `${el.h}px`, transform: `rotate(${el.rotation}deg)` }"
    @keydown="key($event, null)" @pointerdown.stop
  >
    <img class="ghost" :src="src" alt="" draggable="false" :style="{ left: `${full.x}px`, top: `${full.y}px`, width: `${full.W}px`, height: `${full.H}px` }" />
    <div class="win" :style="{ outlineWidth: `${2 / Math.max(0.1, scale)}px` }" />
    <button
      v-for="h in HANDLES" :key="h" type="button" class="h" data-handle :data-crop-handle="h" :style="hpos(h)"
      :aria-label="t(`slides.imageEdit.handle.${h}`)"
      @pointerdown="down($event, h)" @pointermove="move" @pointerup="up" @pointercancel="up" @keydown="key($event, h)"
    />
    <span :id="`crop-hint-${el.id}`" class="sr">{{ t('slides.imageEdit.cropHint') }}</span>
    <span class="sr" role="status" aria-live="polite" data-crop-status>{{ status }}</span>
  </div>
</template>

<style scoped>
.crop { position: absolute; z-index: 9995; outline: none; pointer-events: none; }
.ghost { position: absolute; max-width: none; opacity: 0.55; pointer-events: none; user-select: none; }
.win { position: absolute; inset: 0; outline: solid var(--accent); box-shadow: 0 0 0 100000px color-mix(in srgb, var(--bg) 55%, transparent); pointer-events: none; }
.h { position: absolute; padding: 0; background: var(--bg-elevated); border: 2px solid var(--accent); border-radius: 3px; box-sizing: border-box; touch-action: none; pointer-events: auto; transition: background-color 120ms ease; }
.h:hover { background: var(--accent); }
.h:focus-visible { background: var(--accent); outline: 2px solid var(--border-focus); outline-offset: 2px; }
.sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
@media (prefers-reduced-motion: reduce) { .h { transition: none; } }
</style>
