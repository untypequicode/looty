/**
 * Attend que la version imprimable soit complète avant d'ouvrir la fenêtre d'impression (issue #534) :
 * polices chargées, images décodées (délai maximal, pour ne jamais bloquer l'impression).
 */
export async function printReady(timeoutMs = 4000): Promise<void> {
  await new Promise((r) => requestAnimationFrame(() => r(null)))
  const work = (async () => {
    // Formules du texte (#554) : KaTeX se charge à la demande ; la source LaTeX s'affiche d'ici là.
    const t0 = Date.now()
    while (document.querySelector('.pp-root .sm-pending') && Date.now() - t0 < timeoutMs) await new Promise((r) => setTimeout(r, 50))
    await new Promise((r) => requestAnimationFrame(() => r(null)))
    await document.fonts?.ready
    const imgs = [...document.querySelectorAll<HTMLImageElement>('.pp-root img')]
    await Promise.all(imgs.map((i) => (i.complete ? Promise.resolve() : new Promise((r) => { i.addEventListener('load', r, { once: true }); i.addEventListener('error', r, { once: true }) }))))
    await Promise.all(imgs.map((i) => i.decode?.().catch(() => {})))
    await new Promise((r) => requestAnimationFrame(() => r(null)))
  })()
  await Promise.race([work, new Promise((r) => setTimeout(r, timeoutMs))])
}
