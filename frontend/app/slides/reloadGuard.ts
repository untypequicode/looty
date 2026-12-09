/** Rechargement unique par présentation quand l'interface est plus ancienne que le serveur (même garde que les pages). */
export interface KeyStore { getItem(k: string): string | null; setItem(k: string, v: string): void }

/** Vrai (et mémorisé) la première fois seulement : un second refus ne doit pas faire boucler le rechargement. */
export function shouldReloadOnce(store: KeyStore | null, deckId: string): boolean {
  if (!store) return false
  const key = `looty-reloaded:slides:${deckId}`
  try {
    if (store.getItem(key)) return false
    store.setItem(key, '1')
    return true
  } catch { return false }
}
