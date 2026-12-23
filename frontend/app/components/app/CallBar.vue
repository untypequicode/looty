<script setup lang="ts">
import { AlertCircle, ExternalLink, X } from 'lucide-vue-next'
import { NavigationFailureType, isNavigationFailure } from 'vue-router'
import { useWindowSize } from '@vueuse/core'
import { useFeaturedTile } from '~/composables/useCallTiles'
import { isNativeApp, postNative } from '~/composables/useNative'
import { useI18n } from '~/composables/useI18n'
import { useLayer } from '~/composables/useLayer'
import { useShortcuts } from '~/composables/useShortcuts'
import { useBreakpoint } from '~/composables/useBreakpoint'
import { callState, inCall, peerList, toggleMute, resumeAudio, openCallInBrowser } from '~/composables/useCall'
import { toast } from '~/composables/useToast'
import { callDuration } from '~/utils/callLayout'

/**
 * Appel en cours, monté dans app.vue donc jamais démonté par un changement de page. Trois affichages (callState.view) :
 * « full » (vue d'appel, à la place du contenu), « mini » (vignette) et « pill » (pastille). Ouvrir une autre page, Échap ou
 * « Réduire » passent en vignette ; rien ne se rouvre en grand tout seul. Ctrl/Cmd + Alt + M : micro.
 */
const { t } = useI18n()
const { isMobile } = useBreakpoint()
useShortcuts([{ keys: 'mod+alt+m', global: true, handler: () => { if (!inCall.value) return false; toggleMute() } }])

// Écran d'appel de l'application Android (/w/…/call/…) : la page n'est que l'appel. « Réduire » rend la main à l'application,
// qui garde une petite fenêtre flottante (image dans l'image) : on n'y montre qu'une tuile.
const route = useRoute()
const solo = computed(() => /^\/w\/[^/]+\/call\//.test(route.path))
const { width: winW, height: winH } = useWindowSize()
const tiny = computed(() => solo.value && (winW.value < 300 || winH.value < 260))
const featuredTile = useFeaturedTile()
const full = computed(() => inCall.value && (solo.value || callState.view === 'full'))
function minimize() {
  if (solo.value) postNative('callMinimize')
  else if (callState.view === 'full') callState.view = 'mini'
}
useLayer(full, minimize, { modal: true })
// Autre page ouverte (ou lien de la page déjà affichée dessous) : on veut la voir. Un simple paramètre d'adresse ne compte pas.
const stop = useRouter().afterEach((to, from, failure) => {
  if (!solo.value && (to.path !== from.path || isNavigationFailure(failure, NavigationFailureType.duplicated))) minimize()
  nextTick(track)
})
onBeforeUnmount(stop)

// --- Zone de contenu de la page (sous les onglets, à droite de la barre latérale) ---
const area = reactive({ left: 0, top: 0, width: 0, height: 0 })
let watched: Element | null = null
let ro: ResizeObserver | null = null
function measure() {
  // Téléphone : tout l'écran, moins la barre d'onglets du bas quand elle est là.
  if (isMobile.value) {
    const bar = document.querySelector('.tabbar')?.getBoundingClientRect().height ?? 0
    return void Object.assign(area, { left: 0, top: 0, width: window.innerWidth, height: window.innerHeight - bar })
  }
  const r = watched?.isConnected ? watched.getBoundingClientRect() : null
  Object.assign(area, r && r.width ? { left: r.left, top: r.top, width: r.width, height: r.height } : { left: 0, top: 0, width: window.innerWidth, height: window.innerHeight })
}
function track() {
  const el = document.querySelector('.panes')
  if (el !== watched) { ro?.disconnect(); watched = el; if (el) ro?.observe(el) }
  measure()
}
const onVisible = () => { if (!document.hidden && inCall.value) resumeAudio() }
onMounted(() => {
  ro = new ResizeObserver(measure)
  track()
  window.addEventListener('resize', measure)
  // Onglet qui revient au premier plan : le navigateur a pu suspendre la lecture.
  document.addEventListener('visibilitychange', onVisible)
})
onBeforeUnmount(() => { ro?.disconnect(); window.removeEventListener('resize', measure); document.removeEventListener('visibilitychange', onVisible) })
watch(inCall, () => nextTick(track))
const fullStyle = computed(() => (isMobile.value || solo.value ? { inset: '0' } : { left: `${area.left}px`, top: `${area.top}px`, width: `${area.width}px`, height: `${area.height}px` }))

// --- Durée ---
const now = ref(Date.now())
let clock: ReturnType<typeof setInterval> | null = null
watch(inCall, (on) => {
  if (clock) clearInterval(clock)
  clock = on ? setInterval(() => { now.value = Date.now() }, 1000) : null
}, { immediate: true })
onBeforeUnmount(() => { if (clock) clearInterval(clock) })
const duration = computed(() => (callState.joinedAt ? callDuration(now.value - callState.joinedAt) : ''))

const errorText = computed(() => (callState.error ? t(`calls.errors.${callState.error}`) : ''))
async function inBrowser() {
  if (!(await openCallInBrowser())) toast(t('calls.openBrowserFailed'))
}
</script>

<template>
  <div v-if="inCall" class="callbar" role="region" :aria-label="t('calls.bar')" @pointerdown="resumeAudio">
    <!-- Animée à l'entrée seulement (CSS) : à la sortie, la page doit être libre tout de suite. -->
    <div v-if="full" class="cw-wrap" :class="{ phone: isMobile || solo }" :style="fullStyle">
      <AppCallTile v-if="tiny" :key="featuredTile.key" :tile="featuredTile" small />
      <AppCallView v-else :duration="duration" :can-minimize="!solo || isNativeApp" @minimize="minimize" />
    </div>
    <AppCallMini v-else :pill="callState.view === 'pill'" :duration="duration" :area="area" @expand="callState.view = 'full'" @mini="callState.view = 'mini'" @pill="callState.view = 'pill'" />
    <!-- Son des écrans partagés : joué ici, donc entendu dans les trois affichages. -->
    <template v-for="p in peerList" :key="p.id"><audio v-if="p.shareStream" autoplay :srcObject.prop="p.shareStream" :volume.prop="p.volume" /></template>
  </div>
  <p v-if="callState.error" class="call-error ui-float" role="alert">
    <AlertCircle :size="16" aria-hidden="true" /> <span>{{ errorText }}</span>
    <UiButton v-if="callState.browserPath" size="xs" variant="secondary" :icon="ExternalLink" @click="inBrowser">{{ t('calls.openBrowser') }}</UiButton>
    <button type="button" class="ce-x" :aria-label="t('common.close')" @click="callState.error = null"><X :size="14" /></button>
  </p>
</template>

<style scoped>
/* Sous le tiroir mobile (50), les menus et les fenêtres ; au-dessus du contenu et de la barre d'onglets mobile (35). */
.cw-wrap { position: fixed; z-index: 38; animation: cw-in 180ms var(--ease-out); }
.cw-wrap.phone { z-index: 60; padding-top: var(--safe-top, 0px); background: var(--bg); }
@keyframes cw-in { from { opacity: 0; transform: scale(0.985); } }
.call-error { position: fixed; left: 50%; bottom: calc(24px + var(--safe-bottom)); transform: translateX(-50%); z-index: 1910; display: flex; align-items: center; gap: 10px; width: max-content; max-width: min(560px, calc(100vw - 32px)); margin: 0; padding: 10px 10px 10px 14px; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--bg-elevated); box-shadow: var(--shadow-lg); color: var(--text); font-size: var(--fs-md); line-height: 1.4; }
.call-error > svg { flex: none; color: var(--red); }
.call-error span { flex: 1; }
.ce-x { display: grid; place-items: center; width: 26px; height: 26px; flex: none; color: var(--text-2); border-radius: var(--r-sm); }
.ce-x:hover { background: var(--bg-hover); }
.ce-x:focus-visible { outline: 2px solid var(--accent); }
@media (max-width: 639px) { .call-error { bottom: calc(80px + var(--safe-bottom)); } }
@media (prefers-reduced-motion: reduce) { .cw-wrap { animation: none; } }
</style>
