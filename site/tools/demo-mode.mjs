// Entrée par le mode démo (POST /api/auth/demo/enter) plutôt que par seed-demo + dev-login : pour capturer un Looty
// qui tourne déjà avec le mode démo (LOOTY_DEMO=1 dans screenshots.mjs et videos.mjs).
//   LOOTY=http://127.0.0.1:3315 LOOTY_DEMO=1 CHROMIUM=<chemin> node site/tools/screenshots.mjs …
// Le jeu de données est celui du serveur (espace « Looty Demo », document « Launch plan », premier tableau) : on en
// retrouve les identifiants par l'API, comme le fait seed-demo pour les autres modes.
export const DEMO_MODE = !!process.env.LOOTY_DEMO

/** Apparence forcée sur l'appareil : thème (looty.look) et mode (looty.theme), langue (looty.locale). */
export const appearanceScript = ([lang, mode, look]) => {
  localStorage.setItem('looty.locale', lang)
  localStorage.setItem('looty.theme', mode)
  localStorage.setItem('looty.look', look)
  localStorage.setItem('looty.accent', 'theme')
}

/** Entre dans la démo en tant que `character` (clé : maya, leo…) et retourne les identifiants de l'espace. */
export async function enterDemo(page, base, character, lang) {
  // Requêtes du contexte (même jar de cookies que la page) : pas de souci si la page se recharge en cours de route.
  const api = page.context().request
  const e = await api.post(base + '/api/auth/demo/enter', { data: { character, lang } })
  if (!e.ok()) throw new Error('demo/enter : ' + e.status())
  const { workspaces } = await (await api.get(base + '/api/workspaces')).json()
  const ws = workspaces.find((w) => !w.personal)
  const pages = await (await api.get(base + `/api/workspaces/${ws.id}/pages`)).json()
  const list = Array.isArray(pages) ? pages : pages.pages
  const launch = list.find((p) => /^(Launch plan|Plan de lancement)/i.test(p.title)) || list[0]
  return { workspace: ws.id, launch: launch.id }
}

/** Identifiant du tableau de l'espace (« Looty 2.0 launch »), lu dans la barre latérale. */
export async function firstBoard(page, base, workspace) {
  await page.goto(`${base}/w/${workspace}`, { waitUntil: 'load' })
  const link = page.locator('a[href*="/board/"]').filter({ hasText: /2\.0/ }).first()
  await link.waitFor({ timeout: 20000 })
  return (await link.getAttribute('href')).split('/board/')[1].split(/[/?#]/)[0]
}

export const demoCharacters = [
  { role: 'admin', email: 'maya' },
  { role: 'member', email: 'leo' },
]

/** Cache la barre « Demo » (et la place qu'elle réserve) : elle ne fait pas partie de l'app que l'on montre. */
export const hideDemoBanner = () => {
  const tick = () => {
    document.querySelectorAll('.demo-banner').forEach((el) => el.remove())
    document.documentElement.style.setProperty('--demo-banner-h', '0px')
  }
  setInterval(tick, 50)
}
