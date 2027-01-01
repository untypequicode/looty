import type { D2, CompileOptions, ThemeOverrides } from '@d2lang/d2'
import type { DiagramStyle } from './diagramStyles'
import { sanitizeD2 } from './sanitizeSvg.ts'

/**
 * D2 chargé à la demande : le moteur (WebAssembly) et ses polices sont dans le paquet et tournent dans un worker,
 * rien n'est demandé à un autre site.
 */
const TIMEOUT = 15_000
let engine: Promise<D2> | null = null
const load = () => (engine ??= import('@d2lang/d2').then((m) => new m.D2()).catch((e) => { engine = null; throw e }))

/** Palette du style dans les rôles du thème D2 : N = neutres, B = formes et conteneurs, A = formes spéciales. */
export function d2Theme(style: DiagramStyle, dark: boolean): ThemeOverrides {
  const c = dark ? style.dark : style.light
  return {
    n1: c.text, n2: c.text, n3: c.edge, n4: c.edge, n5: c.accent, n6: c.accent, n7: c.background,
    b1: c.border, b2: c.text, b3: c.border, b4: c.accent, b5: c.node, b6: c.node,
    aa2: c.text, aa4: c.accent, aa5: c.node, ab4: c.accent, ab5: c.node,
  }
}

function options(style: DiagramStyle, dark: boolean, id: string): CompileOptions {
  return {
    layout: style.layout,
    sketch: style.look === 'handDrawn',
    // Thème de base : il ne reste de lui que les couleurs des blocs de code.
    themeID: dark ? 200 : 0,
    themeOverrides: d2Theme(style, dark),
    pad: 16,
    salt: id,
    noXMLTag: true,
    omitVersion: true,
    animateInterval: 0,
  }
}

/** Erreurs du compilateur : `[{ errmsg: "index:1:4: unknown shape" }]` → `1:4: unknown shape`. */
export function d2Error(message: string): string {
  try {
    const list = JSON.parse(message) as { errmsg?: string }[]
    return list.map((x) => String(x.errmsg ?? '').replace(/^index:/, '')).join('\n') || message
  } catch { return message }
}

// Un rendu à la fois : le délai compte le temps d'un diagramme, pas l'attente des autres.
let queue: Promise<unknown> = Promise.resolve()

/** `blocked` : une image d'un autre site a été retirée. */
export function renderD2(id: string, code: string, dark: boolean, style: DiagramStyle): Promise<{ svg: string; blocked: boolean }> {
  const job = queue.then(async () => {
    const d2 = await load()
    let timer: ReturnType<typeof setTimeout> | undefined
    const late = new Promise<never>((_, reject) => {
      timer = setTimeout(() => {
        // Le worker calcule encore : il est arrêté, le diagramme suivant en ouvre un autre.
        engine = null
        void d2.dispose()
        reject(new Error('D2: timeout'))
      }, TIMEOUT)
    })
    try {
      const svg = await Promise.race([d2.renderSVG(code, options(style, dark, id)), late])
      return sanitizeD2(svg, (dark ? style.dark : style.light).edge)
    } catch (e) {
      throw new Error(d2Error((e as Error)?.message ?? String(e)))
    } finally { clearTimeout(timer) }
  })
  queue = job.catch(() => {})
  return job
}
