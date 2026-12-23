<script setup lang="ts">
import { Mic, MicOff, MonitorOff, MonitorUp, PhoneOff, Video, VideoOff } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { callState, canShareScreen, leave, startShare, stopShare, toggleCamera, toggleMute } from '~/composables/useCall'

/** Commandes d'appel, les mêmes dans les trois affichages. Le contenu du slot se place avant « Quitter ». */
defineProps<{ big?: boolean; share?: boolean; camera?: boolean }>()
const { t } = useI18n()
const shareSupported = computed(() => canShareScreen() && callState.share)
</script>

<template>
  <button type="button" class="cc" :class="{ big, off: callState.muted }" :aria-pressed="callState.muted" :aria-label="callState.muted ? t('calls.unmute') : t('calls.mute')" :title="t('calls.muteShortcut')" @click="toggleMute">
    <MicOff v-if="callState.muted" :size="big ? 20 : 16" /><Mic v-else :size="big ? 20 : 16" />
  </button>
  <button v-if="camera && callState.video" type="button" class="cc" :class="{ big, off: !callState.cam }" :aria-pressed="callState.cam" :aria-label="callState.cam ? t('calls.cameraOff') : t('calls.cameraOn')" :title="callState.cam ? t('calls.cameraOff') : t('calls.cameraOn')" @click="toggleCamera">
    <Video v-if="callState.cam" :size="big ? 20 : 16" /><VideoOff v-else :size="big ? 20 : 16" />
  </button>
  <button v-if="share && shareSupported" type="button" class="cc" :class="{ big, on: callState.sharing }" :aria-pressed="callState.sharing" :aria-label="callState.sharing ? t('calls.stopShare') : t('calls.share')" :title="callState.sharing ? t('calls.stopShare') : t('calls.share')" @click="callState.sharing ? stopShare() : startShare()">
    <MonitorOff v-if="callState.sharing" :size="big ? 20 : 16" /><MonitorUp v-else :size="big ? 20 : 16" />
  </button>
  <slot />
  <button type="button" class="cc leave" :class="{ big }" :aria-label="t('calls.leave')" :title="t('calls.leave')" @click="leave"><PhoneOff :size="big ? 20 : 16" /></button>
</template>

<style>
/* Non « scoped » : les boutons du slot (vue d'appel, vignette) portent la même classe. */
.cc { display: grid; place-items: center; flex: none; width: 32px; height: 32px; border-radius: var(--r-md); color: var(--text); background: var(--bg-hover); box-shadow: inset 0 0 0 1px var(--border); transition: background var(--dur-fast), color var(--dur-fast); }
.cc:hover { background: var(--bg-active); }
.cc:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.cc.big { width: 48px; height: 48px; border-radius: var(--r-lg); }
.cc.off { background: var(--red-soft); color: var(--red); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--red) 45%, transparent); }
.cc.on { background: var(--accent); color: var(--text-on-accent); }
.cc.leave { background: var(--red); color: var(--bg); box-shadow: none; }
.cc.big.leave { width: 64px; }
.cc.leave:hover { background: color-mix(in srgb, var(--red) 86%, var(--text)); }
@media (pointer: coarse) { .cc:not(.big) { width: 40px; height: 40px; } }
</style>
