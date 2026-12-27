/**
 * Un Worker sans aucun droit sur Looty : il vit dans un cadre `sandbox` sans origine. Le code d'un notebook publié
 * vient de quelqu'un d'autre ; dans un Worker ordinaire, il pourrait agir avec le compte du visiteur connecté. Ici, le
 * navigateur n'envoie aucun cookie avec ses requêtes et refuse qu'il lise les réponses de Looty.
 */
export interface WorkerLike {
  onmessage: ((e: MessageEvent) => void) | null
  onerror: ((e: { message: string }) => void) | null
  postMessage: (data: unknown, transfer?: Transferable[]) => void
  terminate: () => void
}

/**
 * Relais du cadre : le Worker importe le script par son adresse complète (CORS ouvert sur ces fichiers seulement).
 * Adresse `data:` et non `blob:` : Chromium refuse un Worker module créé par `blob:` dans un cadre sans origine.
 */
const relay = (script: string) => `<!doctype html><script>
const src = ${JSON.stringify(`import ${JSON.stringify(script)}`)}
const w = new Worker('data:text/javascript,' + encodeURIComponent(src), { type: 'module' })
w.onmessage = (e) => parent.postMessage({ message: e.data }, '*')
w.onerror = (e) => parent.postMessage({ error: e.message || 'worker' }, '*')
onmessage = (e) => { if (e.source === parent) w.postMessage(e.data, e.data.files ? e.data.files.map((f) => f.data) : []) }
parent.postMessage({ ready: true }, '*')
<\/script>`

export function isolatedWorker(script: string): WorkerLike {
  const frame = document.createElement('iframe')
  frame.setAttribute('sandbox', 'allow-scripts')
  frame.setAttribute('aria-hidden', 'true')
  frame.tabIndex = -1
  frame.style.cssText = 'position:fixed;width:0;height:0;border:0;visibility:hidden'
  frame.srcdoc = relay(new URL(script, location.origin).href)
  const queue: [unknown, Transferable[]][] = []
  let ready = false
  const w: WorkerLike = {
    onmessage: null,
    onerror: null,
    // L'origine du cadre est « null » : seul le cadre lui-même peut être désigné comme destinataire.
    postMessage: (data, transfer = []) => { if (ready) frame.contentWindow?.postMessage(data, '*', transfer); else queue.push([data, transfer]) },
    terminate: () => { window.removeEventListener('message', receive); frame.remove() },
  }
  function receive(e: MessageEvent) {
    if (e.source !== frame.contentWindow) return
    if (e.data.ready) { ready = true; for (const [d, t] of queue.splice(0)) w.postMessage(d, t) }
    else if (e.data.error) w.onerror?.({ message: String(e.data.error) })
    else w.onmessage?.({ data: e.data.message } as MessageEvent)
  }
  window.addEventListener('message', receive)
  document.body.append(frame)
  return w
}
