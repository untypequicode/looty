<script setup lang="ts">
import type * as Y from 'yjs'
import type { HocuspocusProvider } from '@hocuspocus/provider'
import { ChevronLeft, ChevronRight, Minus, Moon, Pause, Play, Plus, Radio, RotateCcw, Sun } from 'lucide-vue-next'
import { slideSize } from '~/slides/model'
import { getNotes } from '~/slides/present'
import { elapsed, formatClock } from '~/slides/presentSync'
import { usePresentation } from '~/composables/usePresentation'
import { useI18n } from '~/composables/useI18n'
import PresentSlide from './PresentSlide.vue'

/**
 * Vue présentateur (issue #303), dans une seconde fenêtre : diapositive en cours, suivante, notes de
 * l'orateur, minuteur, horloge et progression. Synchronisée avec le diaporama par BroadcastChannel
 * (repli sur localStorage) ; elle peut aussi piloter la présentation et la partager pour être suivie.
 */
const props = defineProps<{ doc: Y.Doc; pageId: string; provider?: HocuspocusProvider | null; canShare?: boolean }>()
const { t } = useI18n()
const P = usePresentation({ doc: props.doc, pageId: props.pageId, provider: props.provider, canShare: props.canShare })
const { ids, steps, pos, screen, slideId, tick, timer, sharing } = P
const size = computed(() => { void tick.value; return slideSize(props.doc) })
const total = computed(() => ids.value.length)
const notes = computed(() => { void tick.value; return getNotes(props.doc, slideId.value) })
const nextPos = computed(() => {
  const c = pos.value
  if (c.step < (steps.value[c.slide] ?? 0)) return { slide: c.slide, step: c.step + 1 }
  return c.slide < total.value - 1 ? { slide: c.slide + 1, step: 0 } : null
})
const nextId = computed(() => (nextPos.value ? ids.value[nextPos.value.slide] ?? '' : ''))

const now = ref(Date.now())
let clockTimer: ReturnType<typeof setInterval> | undefined
const fontSize = ref(22)
const clock = computed(() => new Date(now.value).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }))
const timeText = computed(() => formatClock(elapsed(timer.startedAt, timer.pausedAt, now.value)))
const percent = computed(() => (total.value ? Math.round(((pos.value.slide + 1) / total.value) * 100) : 0))
const ratio = computed(() => size.value.w / size.value.h)
const frameStyle = computed(() => ({ aspectRatio: `${size.value.w} / ${size.value.h}`, width: `min(100%, calc((100dvh - 240px) * ${ratio.value}))` }))
const smallStyle = computed(() => ({ aspectRatio: `${size.value.w} / ${size.value.h}`, width: `min(100%, calc(30dvh * ${ratio.value}))` }))
const timerLabel = computed(() => (timer.startedAt === null ? t('present.timerStart') : timer.pausedAt === null ? t('present.timerPause') : t('present.timerResume')))

function onKey(e: KeyboardEvent) {
  if (e.ctrlKey || e.metaKey || e.altKey) return
  const k = e.key
  const typing = e.target instanceof HTMLElement && e.target.closest('textarea, input, select')
  if (typing) return
  const onControl = e.target instanceof HTMLElement && e.target.closest('button, a')
  if (onControl && (k === ' ' || k === 'Enter')) return
  if (['ArrowRight', 'ArrowDown', 'PageDown', ' ', 'Enter'].includes(k)) { e.preventDefault(); P.next() }
  else if (['ArrowLeft', 'ArrowUp', 'PageUp', 'Backspace'].includes(k)) { e.preventDefault(); P.prev() }
  else if (k === 'Home') { e.preventDefault(); P.first() }
  else if (k === 'End') { e.preventDefault(); P.last() }
  else if (k === 'b' || k === 'B' || k === '.') P.blank('black')
  else if (k === 'w' || k === 'W' || k === ',') P.blank('white')
}
onMounted(() => {
  clockTimer = setInterval(() => { now.value = Date.now() }, 1000)
  P.startTimer()
  if (props.canShare && props.provider) P.share(true)
})
onBeforeUnmount(() => clearInterval(clockTimer))
</script>

<template>
  <div class="pv" tabindex="-1" @keydown="onKey">
    <header class="pv-top">
      <div class="pv-time">
        <span class="pv-label">{{ t('present.elapsed') }}</span>
        <strong class="pv-big" role="timer" :aria-label="`${t('present.elapsed')} ${timeText}`">{{ timeText }}</strong>
        <button type="button" class="pv-btn" :title="timerLabel" :aria-label="timerLabel" @click="P.toggleTimer()"><Pause v-if="timer.startedAt !== null && timer.pausedAt === null" :size="16" /><Play v-else :size="16" /></button>
        <button type="button" class="pv-btn" :title="t('present.timerReset')" :aria-label="t('present.timerReset')" @click="P.resetTimer()"><RotateCcw :size="16" /></button>
      </div>
      <div class="pv-prog" role="progressbar" :aria-label="t('present.progress')" aria-valuemin="0" aria-valuemax="100" :aria-valuenow="percent" :aria-valuetext="t('present.slideOf', { n: pos.slide + 1, total })">
        <span class="pv-bar"><span :style="{ width: `${percent}%` }" /></span>
        <span class="pv-count">{{ t('present.slideOf', { n: pos.slide + 1, total }) }}<template v-if="(steps[pos.slide] ?? 0) > 0"> · {{ t('present.step', { n: pos.step, total: steps[pos.slide] }) }}</template></span>
      </div>
      <div class="pv-time">
        <span class="pv-label">{{ t('present.clock') }}</span>
        <strong class="pv-big">{{ clock }}</strong>
      </div>
    </header>

    <main class="pv-main">
      <section class="pv-cur" :aria-label="t('present.current')">
        <h2 class="pv-h">{{ t('present.current') }}</h2>
        <div class="pv-frame" :style="frameStyle">
          <PresentSlide v-if="slideId" :key="slideId" :doc="doc" :slide-id="slideId" :tick="tick" :step="pos.step" interactive />
          <div v-if="screen" class="pv-screen" :class="screen" />
        </div>
        <div class="pv-nav" role="toolbar" :aria-label="t('present.controls')">
          <button type="button" class="pv-btn wide" :aria-label="t('present.prev')" @click="P.prev()"><ChevronLeft :size="20" /> {{ t('present.prev') }}</button>
          <button type="button" class="pv-btn wide" :aria-label="t('present.next')" @click="P.next()">{{ t('present.next') }} <ChevronRight :size="20" /></button>
          <button type="button" class="pv-btn" :class="{ on: screen === 'black' }" :aria-pressed="screen === 'black'" :title="t('present.black')" :aria-label="t('present.black')" @click="P.blank('black')"><Moon :size="16" /></button>
          <button type="button" class="pv-btn" :class="{ on: screen === 'white' }" :aria-pressed="screen === 'white'" :title="t('present.white')" :aria-label="t('present.white')" @click="P.blank('white')"><Sun :size="16" /></button>
          <button v-if="canShare && provider" type="button" class="pv-btn" :class="{ on: sharing }" :aria-pressed="sharing" :title="sharing ? t('present.sharing') : t('present.notSharing')" :aria-label="t('present.share')" @click="P.share(!sharing)"><Radio :size="16" /></button>
        </div>
      </section>

      <aside class="pv-side">
        <section :aria-label="t('present.upNext')">
          <h2 class="pv-h">{{ t('present.upNext') }}</h2>
          <div v-if="nextPos && nextId" class="pv-frame small" :style="smallStyle">
            <PresentSlide :key="`${nextId}-${nextPos.step}`" :doc="doc" :slide-id="nextId" :tick="tick" :step="nextPos.step" />
          </div>
          <p v-else class="pv-end">{{ t('present.endOfShow') }}</p>
        </section>
        <section class="pv-notes" :aria-label="t('present.notes')">
          <div class="pv-notes-head">
            <h2 class="pv-h">{{ t('present.notes') }}</h2>
            <button type="button" class="pv-btn" :title="t('present.notesSmaller')" :aria-label="t('present.notesSmaller')" @click="fontSize = Math.max(14, fontSize - 2)"><Minus :size="14" /></button>
            <button type="button" class="pv-btn" :title="t('present.notesBigger')" :aria-label="t('present.notesBigger')" @click="fontSize = Math.min(48, fontSize + 2)"><Plus :size="14" /></button>
          </div>
          <div class="pv-notes-body" tabindex="0" :style="{ fontSize: `${fontSize}px` }">{{ notes || t('present.noNotes') }}</div>
        </section>
      </aside>
    </main>
    <p class="pv-hint">{{ t('present.syncHint') }}</p>
  </div>
</template>

<style scoped>
/* Scène fixe sombre : voulue, quel que soit le thème. Teintes dérivées de black/white. */
.pv { --pv-ink: white; --pv-line: color-mix(in srgb, white 14%, transparent); --pv-fill: color-mix(in srgb, white 7%, transparent); --pv-fill-hi: color-mix(in srgb, white 16%, transparent); --pv-mute: color-mix(in srgb, white 72%, transparent); position: fixed; inset: 0; display: flex; flex-direction: column; background: color-mix(in srgb, black 92%, white); color: var(--pv-ink); outline: none; font-family: var(--font); }
.pv-top { display: flex; align-items: center; gap: 24px; padding: 10px 20px; border-bottom: 1px solid var(--pv-line); }
.pv-time { display: flex; align-items: center; gap: 8px; }
.pv-label { font-size: var(--fs-sm); color: var(--pv-mute); }
.pv-big { font-family: var(--font-mono); font-size: 28px; font-weight: 600; font-variant-numeric: tabular-nums; }
.pv-prog { flex: 1; display: flex; flex-direction: column; gap: 4px; min-width: 120px; }
.pv-bar { display: block; height: 6px; border-radius: 3px; background: var(--pv-fill-hi); overflow: hidden; }
.pv-bar > span { display: block; height: 100%; background: var(--blue); transition: width 0.2s; }
.pv-count { font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--pv-mute); }
.pv-main { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 3fr) minmax(260px, 2fr); gap: 20px; padding: 16px 20px; }
.pv-h { margin: 0 0 8px; font-family: var(--font-display); font-size: 16px; font-weight: 600; }
.pv-frame { position: relative; width: 100%; overflow: hidden; border-radius: var(--r-md); border: 1px solid var(--pv-line); background: black; }
.pv-screen { position: absolute; inset: 0; opacity: 0.85; }
.pv-screen.black { background: black; } .pv-screen.white { background: white; }
.pv-nav { display: flex; gap: 8px; margin-top: 12px; flex-wrap: wrap; }
.pv-btn { display: inline-flex; align-items: center; justify-content: center; gap: 4px; min-width: 34px; height: 34px; padding: 0 8px; border: 1px solid var(--pv-line); border-radius: var(--r-sm); background: var(--pv-fill); color: inherit; font: inherit; font-size: var(--fs-md); cursor: pointer; transition: background var(--dur-fast, 120ms) var(--ease, ease); }
.pv-btn.wide { padding: 0 16px; height: 42px; }
.pv-btn:hover { background: var(--pv-fill-hi); }
.pv-btn.on { background: color-mix(in srgb, var(--blue) 40%, transparent); border-color: var(--blue); }
.pv-btn:focus-visible, .pv-notes-body:focus-visible { outline: 2px solid var(--pv-ink); outline-offset: 2px; }
.pv-side { display: flex; flex-direction: column; gap: 16px; min-height: 0; }
.pv-end { margin: 0; color: var(--pv-mute); }
.pv-notes { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.pv-notes-head { display: flex; align-items: center; gap: 6px; }
.pv-notes-head .pv-h { flex: 1; margin: 0; }
.pv-notes-body { flex: 1; min-height: 0; overflow-y: auto; margin-top: 8px; padding: 12px 16px; border: 1px solid var(--pv-line); border-radius: var(--r-md); background: var(--pv-fill); white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.45; }
.pv-hint { margin: 0; padding: 6px 20px 10px; font-size: var(--fs-sm); color: var(--pv-mute); }
@media (max-width: 800px) { .pv-main { grid-template-columns: 1fr; overflow-y: auto; } .pv-top { flex-wrap: wrap; gap: 10px; } }
@media (prefers-reduced-motion: reduce) { .pv-bar > span, .pv-btn { transition: none; } }
</style>
