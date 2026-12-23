import { watch } from 'vue'

/**
 * Application Android : signale à la coque native qu'un appel est actif (service au premier plan : l'audio continue
 * écran éteint, notification avec « Raccrocher », sortie audio) et raccroche quand la notification le demande.
 * Sans effet sur le web et le bureau (pas de `window.LootyApp`).
 */
export default defineNuxtPlugin(() => {
  const native = (window as unknown as { LootyApp?: { postMessage: (m: string) => void } }).LootyApp
  if (!native) return
  // Import différé et non attendu : le module d'appel (yjs) ne retarde pas le démarrage.
  void import('~/composables/useCall').then(({ callState, leave, toggleMute }) => {
    const post = (m: Record<string, unknown>) => native.postMessage(JSON.stringify(m))
    const video = () => callState.cam
    watch(
      () => [callState.status !== 'idle', callState.room?.label ?? '', callState.muted, video()] as const,
      ([active, title, muted, withVideo]) => post({ type: 'call', active, title, muted, video: withVideo }),
      { immediate: false },
    )
    window.addEventListener('looty:call-hangup', () => { void leave() })
    window.addEventListener('looty:call-mute', () => toggleMute())
  })
})
