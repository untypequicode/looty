<script setup lang="ts">
import { Maximize2, MicOff, MonitorUp, PictureInPicture2, Pin, PinOff } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import type { CallTile } from '~/composables/useCallTiles'

/** Une personne ou un écran partagé : vidéo, sinon avatar ; nom, micro coupé, qui parle. Clic : épingler en grand. */
const props = defineProps<{ tile: CallTile; pinned?: boolean; pinnable?: boolean; small?: boolean }>()
const emit = defineEmits<{ (e: 'pin'): void }>()
const { t } = useI18n()
const box = ref<HTMLElement | null>(null)
const video = ref<{ togglePip: () => void } | null>(null)
const pip = typeof document !== 'undefined' && !!document.pictureInPictureEnabled
const label = computed(() => (props.tile.kind === 'share' ? t('calls.sharing', { name: props.tile.name }) : props.tile.name))
function fullscreen() {
  if (document.fullscreenElement) void document.exitFullscreen()
  else void box.value?.requestFullscreen?.().catch(() => {})
}
</script>

<template>
  <figure ref="box" class="ct" :class="[tile.kind, { speaking: tile.speaking, small, 'stage-share': tile.kind === 'share' }]">
    <AppCallVideo v-if="tile.stream" ref="video" :stream="tile.stream" :mirror="tile.self && tile.kind === 'person'" :contain="tile.kind === 'share'" />
    <UiAvatar v-else :name="tile.initials" :src="tile.avatar" :size="small ? 44 : 88" class="ct-avatar" />
    <button v-if="pinnable" type="button" class="ct-pin" :aria-pressed="pinned" :aria-label="t(pinned ? 'calls.unpinName' : 'calls.pinName', { name: label })" @click="emit('pin')" />
    <figcaption class="ct-label">
      <MonitorUp v-if="tile.kind === 'share'" :size="13" aria-hidden="true" />
      <MicOff v-else-if="tile.muted" :size="13" class="ct-muted" :aria-label="t('calls.muted')" />
      <span class="truncate">{{ label }}</span>
      <span v-if="tile.status" class="ct-status">{{ tile.status }}</span>
    </figcaption>
    <span v-if="pinnable" class="ct-tools">
      <button type="button" class="ct-btn" tabindex="-1" aria-hidden="true" @click="emit('pin')"><component :is="pinned ? PinOff : Pin" :size="14" /></button>
      <button v-if="pip && tile.stream" type="button" class="ct-btn" :aria-label="t('calls.pip')" :title="t('calls.pip')" @click="video?.togglePip()"><PictureInPicture2 :size="14" /></button>
      <button v-if="tile.stream" type="button" class="ct-btn" :aria-label="t('calls.fullscreen')" :title="t('calls.fullscreen')" @click="fullscreen"><Maximize2 :size="14" /></button>
    </span>
  </figure>
</template>

<style scoped>
.ct { position: relative; margin: 0; width: 100%; height: 100%; display: grid; place-items: center; overflow: hidden; border-radius: var(--r-lg); background: var(--bg-card); box-shadow: 0 0 0 1px var(--border); }
.ct.small { border-radius: var(--r-md); }
.ct.share { background: var(--bg-code); }
/* Qui parle : anneau d'accent, sans animation (il change trop souvent). */
.ct.speaking::after { content: ''; position: absolute; inset: 0; border-radius: inherit; border: 2px solid var(--accent); pointer-events: none; }
.ct-pin { position: absolute; inset: 0; border-radius: inherit; }
.ct-pin:focus-visible { outline: 2px solid var(--accent); outline-offset: -4px; }
.ct-label { position: absolute; left: 8px; bottom: 8px; display: inline-flex; align-items: center; gap: 6px; max-width: calc(100% - 16px); padding: 3px 8px; border-radius: var(--r-sm); background: var(--bg-elevated); color: var(--text); font-size: var(--fs-sm); pointer-events: none; }
.ct.small .ct-label { left: 5px; bottom: 5px; padding: 2px 6px; font-size: var(--fs-xs); }
.ct-muted { flex: none; color: var(--red); }
.ct-status { flex: none; color: var(--text-2); }
.ct-tools { position: absolute; right: 8px; top: 8px; display: flex; gap: 4px; opacity: 0; transition: opacity var(--dur-fast); }
.ct:hover .ct-tools, .ct:focus-within .ct-tools { opacity: 1; }
.ct.small .ct-tools { right: 5px; top: 5px; }
.ct-btn { display: grid; place-items: center; width: 28px; height: 28px; border-radius: var(--r-sm); background: var(--bg-elevated); color: var(--text); box-shadow: 0 0 0 1px var(--border); }
.ct-btn:hover { background: var(--bg-active); }
.ct-btn:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
@media (hover: none) { .ct-tools { opacity: 1; } .ct.small .ct-tools { display: none; } }
</style>
