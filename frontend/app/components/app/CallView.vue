<script setup lang="ts">
import { useElementSize } from '@vueuse/core'
import { Minimize2, MonitorUp, Settings2, Users } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { useCallTiles } from '~/composables/useCallTiles'
import { callState, peerList, stopShare } from '~/composables/useCall'
import { bestGrid } from '~/utils/callLayout'

/**
 * Vue d'appel : occupe la zone de contenu, la barre latérale reste accessible. Grille de tuiles égales ; un écran
 * partagé ou une personne épinglée passe en grand et les autres vont dans une bande. Commandes centrées en bas,
 * participants et réglages dans un panneau à droite.
 */
defineProps<{ duration: string; canMinimize?: boolean }>()
const emit = defineEmits<{ (e: 'minimize'): void }>()
const { t } = useI18n()
const { people, shares } = useCallTiles()
const panel = ref<'people' | 'settings' | null>(null)
const toggle = (p: 'people' | 'settings') => { panel.value = panel.value === p ? null : p }

const pinned = ref('')
const all = computed(() => [...shares.value, ...people.value])
// Épinglé par la personne, sinon le premier écran partagé. Une épingle devenue vide (départ, fin de partage) retombe.
const focus = computed(() => all.value.find((x) => x.key === pinned.value) ?? shares.value[0] ?? null)
const strip = computed(() => (focus.value ? all.value.filter((x) => x.key !== focus.value!.key) : []))
const pin = (key: string) => { pinned.value = pinned.value === key ? '' : key }

const stage = ref<HTMLElement | null>(null)
const { width, height } = useElementSize(stage)
// Une tuile seule ne remplit pas tout un grand écran.
const fit = computed(() => bestGrid(people.value.length, people.value.length === 1 ? Math.min(width.value, 880) : width.value, height.value))
const side = computed(() => width.value > 760 && width.value > height.value)
const quality = computed(() => t('calls.qualityLabel', { quality: t(`calls.quality.${callState.quality}`) }))
const status = computed(() => (callState.status === 'joining' ? t('calls.connecting') : peerList.value.length ? t('calls.count', { count: people.value.length }) : t('calls.alone')))
</script>

<template>
  <div class="cw">
    <header class="cw-head">
      <h1 class="truncate">{{ callState.room?.label }}</h1>
      <span v-if="duration" class="cw-time">{{ duration }}</span>
      <span v-if="peerList.length" class="cw-quality" :class="`q-${callState.quality}`" role="img" :aria-label="quality" :title="quality" />
      <span class="cw-status truncate" aria-live="polite">{{ status }}</span>
      <UiButton v-if="canMinimize" size="sm" variant="secondary" :icon="Minimize2" class="cw-min" :title="t('calls.minimizeHint')" @click="emit('minimize')">{{ t('calls.minimize') }}</UiButton>
    </header>

    <div v-if="callState.sharing" class="cw-note" role="status">
      <MonitorUp :size="15" aria-hidden="true" /> <span>{{ t('calls.youAreSharing') }}</span>
      <UiButton size="xs" variant="secondary" @click="stopShare">{{ t('calls.stopShare') }}</UiButton>
    </div>
    <p v-if="callState.signalingLost" class="cw-note" role="status">{{ t('calls.signalingLost') }}</p>

    <div class="cw-body" :class="{ 'has-panel': panel }">
      <div ref="stage" class="stage" :class="{ side }" role="group" :aria-label="t('calls.video')">
        <template v-if="focus">
          <div class="cw-focus"><AppCallTile :tile="focus" pinnable :pinned="focus.key === pinned" @pin="pin(focus.key)" /></div>
          <div v-if="strip.length" class="cw-strip">
            <div v-for="x in strip" :key="x.key" class="cw-thumb"><AppCallTile :tile="x" small pinnable @pin="pin(x.key)" /></div>
          </div>
        </template>
        <div v-else class="cw-grid" :style="{ width: `${fit.cols * fit.width + (fit.cols - 1) * 12}px` }">
          <div v-for="x in people" :key="x.key" :style="{ width: `${fit.width}px`, height: `${fit.height}px` }">
            <AppCallTile :tile="x" :pinnable="people.length > 1" @pin="pin(x.key)" />
          </div>
        </div>
      </div>
      <AppCallPanel v-if="panel" class="cw-panel" :tab="panel" :people="people" @close="panel = null" />
    </div>

    <footer class="cw-bar">
      <AppCallControls big share camera>
        <button type="button" class="cc big" :class="{ sel: panel === 'people' }" :aria-expanded="panel === 'people'" :aria-label="t('calls.participants')" :title="t('calls.participants')" @click="toggle('people')"><Users :size="20" /></button>
        <button type="button" class="cc big" :class="{ sel: panel === 'settings' }" :aria-expanded="panel === 'settings'" :aria-label="t('calls.settings')" :title="t('calls.settings')" @click="toggle('settings')"><Settings2 :size="20" /></button>
      </AppCallControls>
    </footer>
  </div>
</template>

<style scoped>
.cw { container-type: size; height: 100%; display: flex; flex-direction: column; background: var(--bg); padding: 0 16px; }
.cw-head { display: flex; align-items: center; gap: 10px; min-height: 56px; flex: none; }
.cw-head h1 { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; min-width: 0; }
.cw-time { flex: none; font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); font-variant-numeric: tabular-nums; }
.cw-status { flex: 1; min-width: 0; font-size: var(--fs-sm); color: var(--text-2); }
.cw-min { flex: none; }
.cw-quality { flex: none; width: 9px; height: 9px; border-radius: 50%; background: var(--text-3); }
.cw-quality.q-good { background: var(--green); }
.cw-quality.q-fair { background: var(--yellow); }
.cw-quality.q-poor { background: var(--red); }
.cw-note { flex: none; display: flex; align-items: center; gap: 8px; margin: 0 0 12px; padding: 8px 12px; border-radius: var(--r-md); background: var(--bg-hover); color: var(--text); font-size: var(--fs-md); }
.cw-note span { flex: 1; }
.cw-body { position: relative; flex: 1; min-height: 0; display: flex; gap: 12px; }
.stage { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 12px; align-items: center; justify-content: center; }
.stage.side { flex-direction: row; align-items: stretch; }
.stage.side .cw-grid { align-self: center; }
.cw-grid { display: flex; flex-wrap: wrap; gap: 12px; justify-content: center; }
.cw-focus { flex: 1; min-width: 0; min-height: 0; align-self: stretch; }
.cw-strip { flex: none; display: flex; gap: 8px; max-width: 100%; overflow: auto; padding: 1px; }
.cw-thumb { flex: none; width: 160px; aspect-ratio: 16 / 9; }
.stage.side .cw-strip { flex-direction: column; width: 202px; }
.stage.side .cw-thumb { width: 200px; }
.cw-panel { flex: none; width: 300px; }
.cw-bar { flex: none; display: flex; align-items: center; justify-content: center; gap: 10px; padding: 14px 0 calc(16px + var(--safe-bottom)); }
.cc.sel { background: var(--accent-soft); color: var(--accent-text); }
@container (max-width: 760px) {
  .cw-panel { position: absolute; inset: 0; width: auto; z-index: 2; }
}
@container (max-width: 480px) {
  .cw-status { display: none; }
  .cw-min { margin-left: auto; }
  .cw-bar { gap: 6px; }
  .cw-bar :deep(.cc.big) { width: 46px; }
}
</style>
