/** Page affichée dans l'application Android native (écran web). */
export const isNativeApp = typeof window !== 'undefined' && !!(window as any).__lootyNative

/** Message à l'application Android (sans effet ailleurs). */
export function postNative(type: string, data: Record<string, unknown> = {}): boolean {
  const app = typeof window !== 'undefined' ? (window as any).LootyApp : null
  if (!app) return false
  app.postMessage(JSON.stringify({ type, ...data }))
  return true
}
/** L'application a son propre écran d'appel : l'appel y continue quand on quitte cette page. */
export const hasCallScreen = () => isNativeApp && !!(window as any).__lootyCaps?.callScreen

/** Retour : historique de la page, sinon retour à l'écran natif. */
export function nativeBack() {
  const app = (window as any).LootyApp
  if (app) app.postMessage(JSON.stringify({ type: 'back' }))
  else history.back()
}
