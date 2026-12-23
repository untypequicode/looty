<script setup lang="ts">
import { useElementSize, useLocalStorage } from '@vueuse/core'
import { ChevronDown, GripVertical, Maximize2, PictureInPicture2, Users } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { useCallTiles } from '~/composables/useCallTiles'
import { callState, peerList } from '~/composables/useCall'
import { featured, isCorner, moveCorner, nearestCorner, type Corner } from '~/utils/callLayout'

/**
 * Appel réduit, pour continuer à utiliser Looty : vignette (la personne qui parle ou l'écran partagé) ou simple pastille
 * (durée, micro, raccrocher). Se glisse d'un coin à l'autre de la zone de contenu, ou aux flèches depuis la poignée.
 */
const props = defineProps<{ pill: boolean; duration: string; area: { left: number; top: number; width: number; height: number } }>()
const emit = defineEmits<{ (e: 'expand'): void; (e: 'mini'): void; (e: 'pill'): void }>()
const { t } = useI18n()
const { people, shares } = useCallTiles()

// Dernière personne qui a parlé (hors soi), gardée au moins 1,5 s pour que la vignette ne saute pas.
const speaker = ref('')
let since = 0
watch(() => peerList.value.find((p) => p.speaking)?.id, (id) => {
  if (!id || id === speaker.value || Date.now() - since < 1500) return
  speaker.value = id
  since = Date.now()
}, { immediate: true })
const tile = computed(() => {
  const id = featured(peerList.value.map((p) => ({ id: p.id, speaking: p.speaking, cam: !!p.camStream, share: !!p.shareStream })), speaker.value)
  return shares.value.find((x) => x.id === id) ?? people.value.find((x) => x.id === id) ?? people.value[people.value.length - 1]!
})
const status = computed(() => (callState.status === 'joining' ? t('calls.connecting') : peerList.value.length ? props.duration : t('calls.alone')))

// --- Position : un coin de la zone de contenu ---
const saved = useLocalStorage<string>('looty.call.corner', 'br')
const corner = computed<Corner>(() => (isCorner(saved.value) ? saved.value : 'br'))
const el = ref<HTMLElement | null>(null)
const { width, height } = useElementSize(el, undefined, { box: 'border-box' })
const drag = ref<{ x: number; y: number } | null>(null)
const M = 16
const rest = computed(() => ({
  x: corner.value[1] === 'l' ? props.area.left + M : props.area.left + props.area.width - width.value - M,
  y: corner.value[0] === 't' ? props.area.top + M : props.area.top + props.area.height - height.value - M,
}))
const at = computed(() => drag.value ?? rest.value)
function onDown(e: PointerEvent) {
  if (e.button !== 0 || (e.target as HTMLElement).closest('button:not(.cm-grip), a')) return
  const [sx, sy, from] = [e.clientX, e.clientY, { ...at.value }]
  const move = (ev: PointerEvent) => {
    if (!drag.value && Math.hypot(ev.clientX - sx, ev.clientY - sy) < 5) return
    drag.value = { x: from.x + ev.clientX - sx, y: from.y + ev.clientY - sy }
  }
  const up = () => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    window.removeEventListener('pointercancel', up)
    if (!drag.value) return
    const a = props.area
    saved.value = nearestCorner(drag.value.x + width.value / 2 - a.left, drag.value.y + height.value / 2 - a.top, a.width, a.height)
    drag.value = null
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
  window.addEventListener('pointercancel', up)
}
function onKey(e: KeyboardEvent) {
  if (!e.key.startsWith('Arrow')) return
  e.preventDefault()
  saved.value = moveCorner(corner.value, e.key)
}
</script>

<template>
  <div ref="el" class="cm ui-float" :class="{ pill, dragging: !!drag, ready: width > 0 }" :style="{ transform: `translate(${Math.round(at.x)}px, ${Math.round(at.y)}px)` }" @pointerdown="onDown">
    <div v-if="!pill" class="cm-media" @dblclick="emit('expand')">
      <AppCallTile :key="tile.key" :tile="tile" small />
    </div>
    <div class="cm-row">
      <button type="button" class="cm-grip" :aria-label="t('calls.moveMini')" :title="t('calls.moveMini')" @keydown="onKey"><GripVertical :size="14" /></button>
      <button type="button" class="cm-info" :title="t('calls.backToCall')" :aria-label="t('calls.backToCall')" @click="pill ? emit('mini') : emit('expand')">
        <span v-if="!pill" class="cm-title truncate">{{ callState.room?.label }}</span>
        <span class="cm-time truncate" :class="{ text: !peerList.length }">{{ status }}</span>
        <span v-if="pill && peerList.length" class="cm-count"><Users :size="12" aria-hidden="true" />{{ people.length }}</span>
      </button>
      <AppCallControls :camera="!pill">
        <template v-if="!pill">
          <button type="button" class="cc" :aria-label="t('calls.hideVideo')" :title="t('calls.hideVideo')" @click="emit('pill')"><ChevronDown :size="16" /></button>
          <button type="button" class="cc" :aria-label="t('calls.expand')" :title="t('calls.expand')" @click="emit('expand')"><Maximize2 :size="16" /></button>
        </template>
        <button v-else type="button" class="cc" :aria-label="t('calls.showVideo')" :title="t('calls.showVideo')" @click="emit('mini')"><PictureInPicture2 :size="16" /></button>
      </AppCallControls>
    </div>
  </div>
</template>

<style scoped>
.cm { position: fixed; left: 0; top: 0; z-index: 1900; width: 348px; max-width: calc(100vw - 32px); visibility: hidden; background: var(--bg-elevated); border: 1px solid var(--border); border-radius: var(--r-lg); box-shadow: var(--shadow-lg); overflow: hidden; cursor: grab; touch-action: none; user-select: none; transition: transform 220ms var(--ease-out); }
.cm.ready { visibility: visible; }
.cm.dragging { transition: none; cursor: grabbing; }
.cm.pill { width: auto; }
.cm-media { aspect-ratio: 16 / 9; padding: 6px 6px 0; }
.cm-row { display: flex; align-items: center; gap: 6px; padding: 8px 8px 8px 4px; }
.cm-grip { flex: none; display: grid; place-items: center; width: 20px; height: 32px; color: var(--text-3); border-radius: var(--r-sm); cursor: inherit; }
.cm-grip:focus-visible, .cm-info:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.cm-info { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; text-align: left; border-radius: var(--r-sm); line-height: 1.35; }
.cm.pill .cm-info { flex-direction: row; align-items: center; gap: 8px; padding: 0 6px 0 0; }
.cm-title { max-width: 100%; font-size: var(--fs-md); font-weight: 600; color: var(--text); }
.cm-time { max-width: 100%; font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); font-variant-numeric: tabular-nums; }
.cm-time.text { font-family: var(--font); }
.cm-count { display: inline-flex; align-items: center; gap: 4px; font-size: var(--fs-sm); color: var(--text-2); font-variant-numeric: tabular-nums; }
@media (prefers-reduced-motion: reduce) { .cm { transition: none; } }
</style>
