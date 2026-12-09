import { getCurrentInstance, onBeforeUnmount, watch, type Ref } from 'vue'
import type * as Y from 'yjs'
import { api } from '~/composables/api'
import { PREVIEW_DELAY, firstSlideSignature, previewDue } from '~/slides/preview'

/**
 * Tient à jour l'aperçu de la première diapositive d'une présentation (issue #549) : une fois la
 * présentation synchronisée, et seulement pour une personne qui peut modifier, l'aperçu est régénéré
 * après un moment de calme quand la première diapositive a changé. Une présentation qui a déjà un aperçu
 * n'en génère pas de nouveau tant que sa première diapositive ne bouge pas. Échec : silencieux, la liste
 * garde l'ancien aperçu ou l'icône.
 */
export function usePreviewSync(o: { wsId: Ref<string>; pageId: string; doc: Y.Doc; tick: Ref<number>; active: Ref<boolean> }): void {
  const ctx = getCurrentInstance()!.appContext
  let saved: string | null = null
  let timer: ReturnType<typeof setTimeout> | null = null
  let alive = true
  let ready = false

  async function run() {
    timer = null
    const sig = firstSlideSignature(o.doc)
    if (!alive || !o.active.value || !previewDue(sig, saved)) return
    try {
      const { firstSlidePreview } = await import('~/slides/exportImage')
      const svg = await firstSlidePreview(ctx, o.doc)
      if (!alive) return
      await api(`/api/workspaces/${o.wsId.value}/pages/${o.pageId}/slides-preview`, { method: 'PUT', body: { svg }, silent: true })
      saved = sig
    } catch { /* l'aperçu est un confort : on réessaiera à la prochaine modification */ }
  }
  const schedule = () => { if (timer) clearTimeout(timer); timer = setTimeout(run, PREVIEW_DELAY) }

  // Premier calme après la synchronisation : l'aperçu connu du serveur vaut pour l'état actuel.
  watch(o.active, async (on) => {
    if (!on || ready) return
    ready = true
    try {
      const r = await api<{ svg: string | null }>(`/api/workspaces/${o.wsId.value}/pages/${o.pageId}/slides-preview`, { silent: true })
      if (r.svg) saved = firstSlideSignature(o.doc)
    } catch { /* hors ligne : on génère */ }
    schedule()
  }, { immediate: true })
  watch(o.tick, () => { if (ready) schedule() })
  onBeforeUnmount(() => { alive = false; if (timer) clearTimeout(timer) })
}
