<script setup lang="ts">
import { Phone, PhoneOff, Mic, MicOff, Video, VideoOff, MonitorUp, Settings2, AlertCircle, X, ExternalLink } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { useShortcuts } from '~/composables/useShortcuts'
import { callState, inCall, peerList, leave, toggleMute, chooseInput, setVolume, resumeAudio, toggleCamera, chooseCamera, startShare, stopShare, canShareScreen, setPtt, setPttKey, openCallInBrowser } from '~/composables/useCall'
import { toast } from '~/composables/useToast'
import { formatBitrate } from '~/utils/callRtc'

/**
 * Barre d'appel flottante : montée dans app.vue, donc jamais démontée par un changement de page.
 * Raccourci : Ctrl/Cmd + Alt + M coupe ou réactive le micro.
 */
const { t } = useI18n()
const open = ref(false)
const visible = computed(() => inCall.value || !!callState.error)
const errorText = computed(() => (callState.error ? t(`calls.errors.${callState.error}`) : ''))
const everyone = computed(() => [{ id: '_me', name: t('calls.you'), muted: callState.muted, speaking: callState.selfSpeaking, self: true, volume: 1, state: 'connected' as const }, ...peerList.value.map((p) => ({ ...p, self: false }))])

useShortcuts([{ keys: 'mod+alt+m', global: true, handler: () => { if (!inCall.value) return false; toggleMute() } }])

const hasVideo = computed(() => !!callState.localCam || !!callState.localShare || peerList.value.some((p) => p.camStream || p.shareStream))
const shareSupported = computed(() => canShareScreen() && callState.share)
const capturing = ref(false)
const onPttKey = (e: KeyboardEvent) => { e.preventDefault(); e.stopPropagation(); if (e.code !== 'Escape') setPttKey(e.code); capturing.value = false }
const pickKey = () => { capturing.value = true; window.addEventListener('keydown', onPttKey, { once: true, capture: true }) }
const keyLabel = computed(() => callState.pttKey.replace(/^Key|^Digit/, '').replace('Backquote', '`'))
const sharers = computed(() => [...(callState.localShare ? [t('calls.you')] : []), ...peerList.value.filter((p) => p.share).map((p) => p.name || t('calls.unknown'))])
const diagnostics = ref(false)
async function inBrowser() {
  if (!(await openCallInBrowser())) toast(t('calls.openBrowserFailed'))
}
const qualityLabel = computed(() => t(`calls.quality.${callState.quality}`))

function stateText(p: { state: string; self: boolean; reconnecting?: boolean }) {
  if (p.self) return ''
  if (p.reconnecting) return t('calls.reconnecting')
  return p.state === 'connected' ? '' : p.state === 'failed' ? t('calls.failed') : t('calls.connecting')
}
const ms = (v: number | null | undefined) => (v == null ? '–' : `${Math.round(v)} ms`)
const pct = (v: number) => `${(v * 100).toFixed(1)} %`
const onCamera = (e: Event) => { void chooseCamera((e.target as HTMLSelectElement).value) }
const onVolume = (id: string, e: Event) => setVolume(id, Number((e.target as HTMLInputElement).value))
const onDevice = (e: Event) => { void chooseInput((e.target as HTMLSelectElement).value) }
// Onglet qui revient au premier plan : le navigateur a pu suspendre la lecture.
onMounted(() => document.addEventListener('visibilitychange', () => { if (!document.hidden && inCall.value) resumeAudio() }))
</script>

<template>
  <div v-if="visible" class="callbar ui-float" :class="{ wide: hasVideo }" role="region" :aria-label="t('calls.bar')" @pointerdown="resumeAudio">
    <AppCallStage v-if="inCall" />
    <p v-if="inCall && sharers.length" class="cb-sharing" role="status"><MonitorUp :size="14" /> {{ t('calls.sharingNow', { names: sharers.join(', ') }) }}</p>
    <p v-if="inCall && callState.signalingLost" class="cb-warn" role="status">{{ t('calls.signalingLost') }}</p>
    <p v-if="callState.error" class="cb-error" role="alert">
      <AlertCircle :size="15" /> <span>{{ errorText }}</span>
      <UiButton v-if="callState.browserPath" size="xs" variant="secondary" :icon="ExternalLink" class="cb-browser" @click="inBrowser">{{ t('calls.openBrowser') }}</UiButton>
      <button type="button" class="cb-icon" :aria-label="t('common.close')" @click="callState.error = null"><X :size="14" /></button>
    </p>
    <div v-if="open && inCall" class="cb-panel">
      <label class="cb-field">
        <span>{{ t('calls.microphone') }}</span>
        <select :value="callState.inputId" @change="onDevice">
          <option value="">{{ t('calls.defaultMic') }}</option>
          <option v-for="d in callState.devices" :key="d.id" :value="d.id">{{ d.label }}</option>
        </select>
      </label>
      <label v-if="callState.cameras.length" class="cb-field">
        <span>{{ t('calls.camera') }}</span>
        <select :value="callState.cameraId" @change="onCamera">
          <option value="">{{ t('calls.defaultCamera') }}</option>
          <option v-for="d in callState.cameras" :key="d.id" :value="d.id">{{ d.label }}</option>
        </select>
      </label>
      <div class="cb-field cb-ptt">
        <label><input type="checkbox" :checked="callState.ptt" @change="setPtt(($event.target as HTMLInputElement).checked)" /> {{ t('calls.ptt') }}</label>
        <span v-if="callState.ptt">{{ t('calls.pttHint', { key: keyLabel }) }} <button type="button" class="cb-link" @click="pickKey">{{ capturing ? t('calls.pttPress') : t('calls.pttChange') }}</button></span>
      </div>
      <ul class="cb-list" :aria-label="t('calls.participants')">
        <li v-for="p in everyone" :key="p.id" class="cb-peer" :class="{ speaking: p.speaking }">
          <UiAvatar :name="p.name" :size="22" :ring="p.speaking" />
          <span class="cb-name">{{ p.name || t('calls.unknown') }}<em v-if="stateText(p)"> · {{ stateText(p) }}</em></span>
          <MicOff v-if="p.muted" :size="14" class="cb-off" :aria-label="t('calls.muted')" />
          <input v-if="!p.self" type="range" min="0" max="1" step="0.05" :value="p.volume" class="cb-vol" :aria-label="t('calls.volume', { name: p.name || t('calls.unknown') })" @input="onVolume(p.id, $event)" />
        </li>
      </ul>
      <button type="button" class="cb-link" :aria-expanded="diagnostics" @click="diagnostics = !diagnostics">{{ t('calls.diagnostics') }}</button>
      <table v-if="diagnostics" class="cb-diag" :aria-label="t('calls.diagnostics')">
        <thead><tr><th>{{ t('calls.participants') }}</th><th>{{ t('calls.rtt') }}</th><th>{{ t('calls.loss') }}</th><th>{{ t('calls.jitter') }}</th><th>↑</th><th>↓</th></tr></thead>
        <tbody>
          <tr v-for="p in peerList" :key="p.id" :class="`q-${p.quality}`">
            <td>{{ p.name || t('calls.unknown') }}</td>
            <td>{{ ms(p.stats?.rtt) }}</td>
            <td>{{ p.stats ? pct(p.stats.loss) : '–' }}</td>
            <td>{{ p.stats ? ms(p.stats.jitter) : '–' }}</td>
            <td>{{ p.stats ? formatBitrate(p.stats.up) : '–' }}</td>
            <td>{{ p.stats ? formatBitrate(p.stats.down) : '–' }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <div v-if="inCall" class="cb-row">
      <NuxtLink v-if="callState.room" :to="callState.room.to" class="cb-title" :title="t('calls.open')"><Phone :size="14" /><span class="truncate">{{ callState.room.label }}</span></NuxtLink>
      <span class="cb-avatars" aria-hidden="true">
        <UiAvatar v-for="p in everyone" :key="p.id" :name="p.name" :size="22" :ring="p.speaking" />
      </span>
      <span class="cb-status" aria-live="polite">
        <template v-if="callState.status === 'joining'">{{ t('calls.connecting') }}</template>
        <template v-else-if="!peerList.length">{{ t('calls.alone') }}</template>
        <template v-else>{{ t('calls.count', { count: everyone.length }) }}</template>
      </span>
      <span v-if="peerList.length" class="cb-quality" :class="`q-${callState.quality}`" role="img" :aria-label="t('calls.qualityLabel', { quality: qualityLabel })" :title="t('calls.qualityLabel', { quality: qualityLabel })" />
      <button v-if="callState.video" type="button" class="cb-btn" :class="{ on: callState.cam }" :aria-pressed="callState.cam" :aria-label="callState.cam ? t('calls.cameraOff') : t('calls.cameraOn')" @click="toggleCamera">
        <Video v-if="callState.cam" :size="16" /><VideoOff v-else :size="16" />
      </button>
      <button v-if="shareSupported" type="button" class="cb-btn" :class="{ off: callState.sharing }" :aria-pressed="callState.sharing" :aria-label="callState.sharing ? t('calls.stopShare') : t('calls.share')" :title="callState.sharing ? t('calls.stopShare') : t('calls.share')" @click="callState.sharing ? stopShare() : startShare()">
        <MonitorUp :size="16" />
      </button>
      <button type="button" class="cb-btn" :class="{ off: callState.muted }" :aria-pressed="callState.muted" :aria-label="callState.muted ? t('calls.unmute') : t('calls.mute')" :title="t('calls.muteShortcut')" @click="toggleMute">
        <MicOff v-if="callState.muted" :size="16" /><Mic v-else :size="16" />
      </button>
      <button type="button" class="cb-btn" :aria-expanded="open" :aria-label="t('calls.settings')" @click="open = !open"><Settings2 :size="16" /></button>
      <button type="button" class="cb-btn leave" :aria-label="t('calls.leave')" @click="leave"><PhoneOff :size="16" /></button>
    </div>
  </div>
</template>

<style scoped>
.callbar {
  position: fixed;
  left: 50%;
  transform: translateX(-50%);
  bottom: calc(16px + var(--safe-bottom));
  z-index: 1900;
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-width: min(560px, calc(100vw - 24px));
  background: var(--bg-elevated);
  border: 1px solid var(--border);
  border-radius: var(--r-md);
  box-shadow: var(--shadow-pop, var(--shadow-lg));
  padding: 8px 10px;
  font-size: var(--fs-md);
}
.callbar.wide { width: min(760px, calc(100vw - 24px)); max-width: min(760px, calc(100vw - 24px)); max-height: calc(100vh - 32px); overflow-y: auto; }
.cb-sharing { display: flex; align-items: center; gap: 6px; margin: 0; color: var(--accent-text, var(--accent)); font-size: var(--fs-sm, 12px); }
.cb-warn { margin: 0; color: var(--yellow, var(--text-2)); font-size: var(--fs-sm, 12px); }
.cb-quality { width: 10px; height: 10px; border-radius: 50%; flex: none; background: var(--text-3); }
.cb-quality.q-good { background: var(--green); }
.cb-quality.q-fair { background: var(--yellow); }
.cb-quality.q-poor { background: var(--red); }
.cb-link { align-self: flex-start; color: var(--accent-text, var(--accent)); font-size: var(--fs-sm, 12px); }
.cb-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.cb-diag { width: 100%; border-collapse: collapse; font-family: var(--font-mono); font-size: 11px; font-variant-numeric: tabular-nums; }
.cb-diag th, .cb-diag td { text-align: right; padding: 2px 4px; white-space: nowrap; }
.cb-diag th:first-child, .cb-diag td:first-child { text-align: left; overflow: hidden; text-overflow: ellipsis; max-width: 120px; }
.cb-diag tr.q-fair td { color: var(--yellow, inherit); }
.cb-diag tr.q-poor td { color: var(--red); }
.cb-row { display: flex; align-items: center; gap: 8px; min-width: 0; }
.cb-title { display: flex; align-items: center; gap: 6px; min-width: 0; max-width: 160px; color: var(--accent-text, var(--accent)); font-weight: 500; }
.cb-avatars { display: flex; gap: 4px; flex: none; }
.cb-status { font-family: var(--font-mono); color: var(--text-2); font-size: var(--fs-sm, 12px); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex: 1; min-width: 0; }
.cb-btn { display: grid; place-items: center; width: 30px; height: 30px; flex: none; border-radius: var(--r-sm); color: var(--text); background: var(--bg-hover); border: 1px solid var(--border); transition: background var(--dur-fast); }
.cb-btn:hover { background: var(--bg-active, var(--bg-hover)); }
.cb-btn:focus-visible, .cb-icon:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.cb-btn.on { background: var(--accent); color: var(--text-on-accent); }
.cb-btn.off { background: var(--red); color: var(--text-on-accent); }
.cb-btn.leave { background: var(--red); color: var(--text-on-accent); }
.cb-error { display: flex; align-items: center; gap: 8px; margin: 0; color: var(--red); line-height: 1.35; }
.cb-error span { flex: 1; }
.cb-icon { display: grid; place-items: center; width: 22px; height: 22px; color: var(--text-3); border-radius: var(--r-xs); }
.cb-panel { display: flex; flex-direction: column; gap: 8px; padding-bottom: 6px; border-bottom: 1px solid var(--border); }
.cb-field { display: flex; flex-direction: column; gap: 4px; color: var(--text-2); font-size: var(--fs-sm, 12px); }
.cb-field select { background: var(--bg); color: var(--text); border: 1px solid var(--border); border-radius: var(--r-sm); padding: 4px 6px; }
.cb-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
.cb-peer { display: flex; align-items: center; gap: 8px; }
.cb-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.cb-name em { color: var(--text-3); font-style: normal; }
.cb-off { color: var(--red); flex: none; }
.cb-vol { width: 90px; flex: none; accent-color: var(--accent); }
.cb-peer.speaking .cb-name { font-weight: 600; }
@media (max-width: 639px) { .callbar { bottom: calc(72px + var(--safe-bottom)); } }
</style>
