// Nouvelles versions : la question est posée au super-administrateur tant que personne n'a choisi, une réponse la fait
// disparaître, et le réglage se retrouve dans Administration > Instance. (L'instance de test ne pose pas la question
// d'elle-même : la première lecture est simulée ; aucune requête ne part vers GitHub.)
import { B, WS, OUT, ok, launch, login, api, failed } from '../lib/index.mjs'

const { browser, page: p, errors } = await launch(1400, 900)
await login(p)
const real = await api(p, '/api/admin/updates')
ok('par défaut : désactivée, et pas de question en développement', real.enabled === false && real.ask === false && real.locked === false, JSON.stringify(real))

let ask = true
const puts = []
await p.route((u) => u.pathname === '/api/admin/updates', async (r) => {
  if (r.request().method() === 'PUT') { ask = false; puts.push(r.request().postDataJSON()); return r.continue() }
  return ask ? r.fulfill({ json: { enabled: false, locked: false, ask: true, email_available: true } }) : r.continue()
})
const dialog = p.getByRole('dialog', { name: /^(Hear about new versions|Être prévenu des nouvelles versions)/ })
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' })
ok('la question s’affiche', await dialog.waitFor({ timeout: 10000 }).then(() => true, () => false))
await p.waitForTimeout(400)
await p.screenshot({ path: OUT + 'update-check.png' })
await p.keyboard.press('Escape')
await dialog.waitFor({ state: 'detached' })
await p.reload({ waitUntil: 'networkidle' })
ok('fermée sans répondre : elle revient', await dialog.waitFor({ timeout: 10000 }).then(() => true, () => false))
await dialog.getByRole('button', { name: /^\s*(No thanks|Non merci)\s*$/ }).click()
await dialog.waitFor({ state: 'detached' })
ok('« Non merci » est enregistré', puts.length === 1 && puts[0].enabled === false, JSON.stringify(puts))
await p.goto(`${B}/w/${WS}/settings/admin-instance`, { waitUntil: 'networkidle' })
ok('la question ne revient pas', !(await dialog.count()))
ok('le réglage est dans Administration > Instance', await p.getByTestId('update-check').waitFor({ timeout: 8000 }).then(() => true, () => false))

ok('aucune erreur page', !errors.length, errors.join(' | '))
await browser.close()
process.exit(failed() ? 1 : 0)
