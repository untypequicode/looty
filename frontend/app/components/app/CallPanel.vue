<script setup lang="ts">
import { MicOff, X } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { callState, peerList, chooseCamera, chooseInput, setPtt, setPttKey, setVolume } from '~/composables/useCall'
import { formatBitrate } from '~/utils/callRtc'
import type { CallTile } from '~/composables/useCallTiles'

/** Panneau de droite de la vue d'appel : participants (volume de chacun) ou réglages (micro, caméra, liaison). */
defineProps<{ tab: 'people' | 'settings'; people: CallTile[] }>()
const emit = defineEmits<{ (e: 'close'): void }>()
const { t } = useI18n()
const diagnostics = ref(false)
const capturing = ref(false)
const onPttKey = (e: KeyboardEvent) => { e.preventDefault(); e.stopPropagation(); if (e.code !== 'Escape') setPttKey(e.code); capturing.value = false }
const pickKey = () => { capturing.value = true; window.addEventListener('keydown', onPttKey, { once: true, capture: true }) }
onBeforeUnmount(() => window.removeEventListener('keydown', onPttKey, { capture: true }))
const keyLabel = computed(() => callState.pttKey.replace(/^Key|^Digit/, '').replace('Backquote', '`'))
const volumeOf = (id: string) => callState.peers[id]?.volume ?? 1
const ms = (v: number | null | undefined) => (v == null ? '–' : `${Math.round(v)} ms`)
const pct = (v: number) => `${(v * 100).toFixed(1)} %`
const value = (e: Event) => (e.target as HTMLInputElement | HTMLSelectElement).value
</script>

<template>
  <aside class="cp-side" :aria-label="t(tab === 'people' ? 'calls.participants' : 'calls.settings')">
    <header class="cp-head">
      <h2>{{ t(tab === 'people' ? 'calls.participants' : 'calls.settings') }}</h2>
      <UiButton size="sm" variant="ghost" :icon="X" :aria-label="t('common.close')" @click="emit('close')" />
    </header>
    <div class="cp-scroll">
      <ul v-if="tab === 'people'" class="cp-list">
        <li v-for="p in people" :key="p.key" class="cb-peer">
          <UiAvatar :name="p.initials" :src="p.avatar" :size="28" />
          <span class="cp-name truncate" :class="{ speaking: p.speaking }">{{ p.name }}<em v-if="p.status"> · {{ p.status }}</em></span>
          <MicOff v-if="p.muted" :size="15" class="cb-off" :aria-label="t('calls.muted')" />
          <input v-if="!p.self" type="range" min="0" max="1" step="0.05" :value="volumeOf(p.id)" class="cp-vol" :aria-label="t('calls.volume', { name: p.name })" @input="setVolume(p.id, Number(value($event)))" />
        </li>
      </ul>
      <template v-else>
        <label class="cp-field">
          <span>{{ t('calls.microphone') }}</span>
          <select :value="callState.inputId" @change="chooseInput(value($event))">
            <option value="">{{ t('calls.defaultMic') }}</option>
            <option v-for="d in callState.devices" :key="d.id" :value="d.id">{{ d.label }}</option>
          </select>
        </label>
        <label v-if="callState.cameras.length" class="cp-field">
          <span>{{ t('calls.camera') }}</span>
          <select :value="callState.cameraId" @change="chooseCamera(value($event))">
            <option value="">{{ t('calls.defaultCamera') }}</option>
            <option v-for="d in callState.cameras" :key="d.id" :value="d.id">{{ d.label }}</option>
          </select>
        </label>
        <div class="cp-field">
          <label class="cp-switch"><span>{{ t('calls.ptt') }}</span><UiSwitch :model-value="callState.ptt" @update:model-value="setPtt" /></label>
          <p v-if="callState.ptt">{{ t('calls.pttHint', { key: keyLabel }) }} <button type="button" class="cp-link" @click="pickKey">{{ capturing ? t('calls.pttPress') : t('calls.pttChange') }}</button></p>
        </div>
        <button type="button" class="cp-link" :aria-expanded="diagnostics" @click="diagnostics = !diagnostics">{{ t('calls.diagnostics') }}</button>
        <dl v-for="p in diagnostics ? peerList : []" :key="p.id" class="cb-diag" :class="`q-${p.quality}`">
          <dt>{{ p.name || t('calls.unknown') }}</dt>
          <dd><span>{{ t('calls.rtt') }}</span> {{ ms(p.stats?.rtt) }}</dd>
          <dd><span>{{ t('calls.loss') }}</span> {{ p.stats ? pct(p.stats.loss) : '–' }}</dd>
          <dd><span>{{ t('calls.jitter') }}</span> {{ ms(p.stats?.jitter) }}</dd>
          <dd><span>↑ / ↓</span> {{ p.stats ? `${formatBitrate(p.stats.up)} / ${formatBitrate(p.stats.down)}` : '–' }}</dd>
        </dl>
      </template>
    </div>
  </aside>
</template>

<style scoped>
.cp-side { display: flex; flex-direction: column; min-height: 0; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-lg); overflow: hidden; }
.cp-head { display: flex; align-items: center; justify-content: space-between; padding: 8px 8px 8px 16px; border-bottom: 1px solid var(--border); }
.cp-head h2 { margin: 0; font-family: var(--font-display); font-size: 15px; font-weight: 600; }
.cp-scroll { flex: 1; min-height: 0; overflow-y: auto; padding: 12px 16px; display: flex; flex-direction: column; gap: 16px; }
.cp-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
.cb-peer { display: grid; grid-template-columns: 28px minmax(0, 1fr) auto; align-items: center; gap: 4px 10px; padding: 8px 0; }
.cb-peer + .cb-peer { border-top: 1px solid var(--border); }
.cp-name { font-size: var(--fs-md); }
.cp-name.speaking { font-weight: 600; }
.cp-name em { color: var(--text-2); font-style: normal; }
.cb-off { color: var(--red); }
.cp-vol { grid-column: 2 / -1; width: 100%; accent-color: var(--accent); }
.cp-field { display: flex; flex-direction: column; gap: 6px; color: var(--text-2); font-size: var(--fs-sm); }
.cp-field select { width: 100%; height: 32px; padding: 0 8px; background: var(--bg-input); color: var(--text); border: 1px solid var(--border-strong); border-radius: var(--r-sm); font-size: var(--fs-md); }
.cp-field select:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.cp-field p { margin: 0; line-height: 1.5; }
.cp-switch { display: flex; align-items: center; justify-content: space-between; color: var(--text); font-size: var(--fs-md); }
.cp-link { align-self: flex-start; color: var(--accent-text); font-size: var(--fs-sm); }
.cp-link:hover { text-decoration: underline; }
.cp-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: var(--r-xs); }
.cb-diag { margin: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 4px 12px; font-family: var(--font-mono); font-size: var(--fs-xs); font-variant-numeric: tabular-nums; }
.cb-diag dt { grid-column: 1 / -1; font-family: var(--font); font-size: var(--fs-sm); font-weight: 600; }
.cb-diag dd { margin: 0; }
.cb-diag dd span { color: var(--text-2); }
.cb-diag.q-poor dd { color: var(--red); }
</style>
