// Stockage externe : connexion à Nextcloud par le navigateur, liens et copies dans une page et une tâche, Google Drive, révocation.
import { B, WS, OUT, ok, launch, login, api } from '../lib/index.mjs'
import { startStorage } from '../lib/mock-storage.mjs'

const cloud = await startStorage()
const { browser, page: p, errors } = await launch(1440, 900)
p.setDefaultTimeout(15000)
await login(p)
await api(p, `/api/workspaces/${WS}/prefs`, 'PATCH', { modes: { docs: 'write', boards: 'write', calendar: 'write' }, modesChosen: true })
// Un essai interrompu laisse un compte vers un faux serveur arrêté.
for (const a of (await api(p, '/api/user/external-storage')).accounts) await api(p, `/api/user/external-storage/${a.id}`, 'DELETE')
const shot = async (name) => { for (const s of ['light', 'dark']) { await p.emulateMedia({ colorScheme: s }); await p.waitForTimeout(300); await p.screenshot({ path: `${OUT}external-storage-${name}-${s}.png` }) } }
const dialog = p.getByRole('dialog').last()
const button = (name) => dialog.getByRole('button', { name })
const row = (name) => dialog.locator('.sp-row', { hasText: name })

// Connexion depuis les réglages.
await p.goto(`${B}/w/${WS}/settings/external-storage`, { waitUntil: 'networkidle' })
await p.getByRole('button', { name: /^(Connecter un stockage|Connect a storage)$/ }).click()
await dialog.getByRole('textbox').fill(`${cloud.state.base}/index.php/apps/files`)
await shot('connect')
const [consent] = await Promise.all([p.context().waitForEvent('page'), button(/Nextcloud$/).click()])
await consent.waitForURL('**/login/flow')
ok('la page de Nextcloud ne peut pas piloter celle de Looty', await consent.evaluate(() => window.opener === null))
await consent.close()
const account = p.locator('.settings-row', { hasText: 'alice@cloud.test' })
ok('compte connecté après l’accord dans Nextcloud', await account.waitFor().then(() => true, () => false))
ok('fenêtre de connexion fermée', await p.locator('.dialog-wrap').waitFor({ state: 'detached' }).then(() => true, () => false))
await shot('settings')

// Page : un lien, puis deux copies.
const pg = await api(p, `/api/workspaces/${WS}/pages`, 'POST', { title: 'Stockage', content: '<p></p>' })
const editor = p.locator('.ProseMirror').first()
const openPicker = async () => {
  await editor.locator('p').last().click()
  await p.keyboard.press('End')
  await p.keyboard.type('/nextcloud')
  await p.keyboard.press('Enter')
  await row('notes.txt').or(row('Cours')).first().waitFor()
  if (await row('Cours').count()) await row('Cours').click()
  await row('notes.txt').waitFor()
}
const attach = async (mode) => {
  await dialog.getByRole('radio', { name: mode === 'copy' ? /^(Copie|Copy)/ : /^(Lien|Link)/ }).check()
  await button(/^(Joindre|Attach)$/).click()
}
await p.goto(`${B}/w/${WS}/doc/${pg.id}`, { waitUntil: 'networkidle' })
const edit = p.locator('header').getByRole('button', { name: /^(Edit|Modifier)$/ })
if (await edit.count()) await edit.first().click()
await p.locator('.ProseMirror[contenteditable=true]').first().waitFor()
await openPicker()
await row('plan d’été.pdf').click()
await shot('picker')
await attach('link')
ok('lien vers la page Nextcloud du fichier', await editor.locator(`a[href="${cloud.state.base}/index.php/f/2"]`).waitFor().then(() => true, () => false))
await p.locator('.dialog-wrap').waitFor({ state: 'detached' })
await openPicker()
ok('dernier dossier retrouvé', (await dialog.locator('.sp-path button').last().innerText()) === 'Cours')
await dialog.getByRole('searchbox').fill('ete')
ok('filtre sans accents', (await dialog.locator('.sp-row').count()) === 1)
await row('plan d’été.pdf').click()
await dialog.getByRole('searchbox').fill('')
await row('notes.txt').click()
await attach('copy')
ok('copie du PDF affichée', await editor.locator('.pdf-page canvas').first().waitFor().then(() => true, () => false))
const copy = await editor.locator('a[href^="/uploads/"]', { hasText: 'notes.txt' }).getAttribute('href')
ok('copie du texte lisible dans Looty', (await p.evaluate((u) => fetch(u).then((r) => r.text()), copy)) === 'Bonjour les notes')
await shot('page')

// Tâche.
const board = await api(p, `/api/workspaces/${WS}/boards`, 'POST', { name: 'Stockage', with_default_columns: true })
const full = await api(p, `/api/boards/${board.id}`)
const task = await api(p, `/api/boards/columns/${full.columns[0].id}/tasks`, 'POST', { title: 'Relire' })
await p.goto(`${B}/w/${WS}/board/${board.id}?task=${task.id}`, { waitUntil: 'networkidle' })
const attachments = p.locator('.att')
const cloudButton = attachments.getByRole('button', { name: /stockage externe|external storage/ }).first()
await cloudButton.click()
await dialog.locator('.sp-path button').first().click()
await row('photo.png').click()
await attach('link')
await attachments.locator('.att-link', { hasText: 'photo.png' }).waitFor()
await cloudButton.click()
await row('photo.png').click()
await attach('copy')
await attachments.locator('.att-thumb').waitFor()
ok('tâche : lien et copie comptés ensemble', (await attachments.locator('.att-count').innerText()) === '2')
await shot('task')
await attachments.getByRole('button', { name: /^(Retirer le lien|Remove the link)$/ }).click()
await attachments.locator('.att-link').waitFor({ state: 'detached' })
ok('lien retiré, copie gardée', (await attachments.locator('.att-thumb').count()) === 1)

// Google Drive : la fenêtre de Google et les réponses de son API sont simulées.
await p.context().route('https://accounts.google.com/**', (route) => {
  const asked = new URL(route.request().url()).searchParams
  route.fulfill({ status: 302, headers: { location: `${asked.get('redirect_uri')}?state=${asked.get('state')}&code=c0de&picked_file_ids=doc1,form1&scope=${asked.get('scope')}` } })
})
let returned
p.context().on('request', (r) => { if (r.url().endsWith('/google/return')) returned = r.postDataJSON() })
await p.route('**/api/user/external-storage/google/files', (route) => route.fulfill({ json: returned ? { grant: 'sealed', files: [
  { id: 'doc1', name: 'Compte rendu', size: null, modified: '2026-01-12T09:39:20Z', link: 'https://docs.google.com/document/d/doc1/edit', copyable: true, converted: 'pdf' },
  { id: 'form1', name: 'Sondage', size: null, modified: null, link: 'https://docs.google.com/forms/d/form1/edit', copyable: false, converted: null },
] } : { files: null } }))
await cloudButton.click()
await dialog.getByRole('tab', { name: 'Google Drive' }).click()
await shot('google')
const [picker] = await Promise.all([p.context().waitForEvent('page'), dialog.getByRole('link', { name: 'Google Drive' }).click()])
await row('Sondage').waitFor()
ok('le choix fait chez Google revient dans Looty', returned?.code === 'c0de' && returned.picked.join() === 'doc1,form1')
ok('la fenêtre de Google se referme', picker.isClosed() || await picker.waitForEvent('close').then(() => true, () => false))
await dialog.getByRole('radio', { name: /^(Copie|Copy)/ }).check()
ok('un formulaire Google ne se copie pas : lien annoncé', await dialog.locator('.sp-more-note').isVisible())
await shot('google-chosen')
await attach('link')
ok('fichiers Google joints par des liens', await attachments.locator('.att-link', { hasText: 'Sondage' }).waitFor().then(() => true, () => false))

// Mot de passe refusé : proposer de reconnecter.
cloud.state.revoked = true
await cloudButton.click()
await dialog.getByRole('tab').first().click()
ok('accès révoqué : reconnexion proposée', await button(/^(Reconnecter|Reconnect)$/).waitFor().then(() => true, () => false))
cloud.state.revoked = false
await p.keyboard.press('Escape')

await p.goto(`${B}/w/${WS}/settings/external-storage`, { waitUntil: 'networkidle' })
await account.getByRole('button', { name: /^(Reconnecter|Reconnect)$/ }).click()
ok('reconnexion préremplie avec l’adresse du compte', (await dialog.getByRole('textbox').inputValue()).startsWith(cloud.state.base))
await shot('reconnect')
await p.keyboard.press('Escape')
await p.locator('.dialog-wrap').waitFor({ state: 'detached' })
await account.getByRole('button', { name: /^(Déconnecter|Disconnect)$/ }).click()
await button(/^(Déconnecter|Disconnect)$/).click()
await account.waitFor({ state: 'detached' })
ok('déconnexion : mot de passe d’application révoqué', cloud.state.revoked)

// Les autres services gardent leur nom, et la reconnexion ne redemande que le mot de passe.
cloud.state.revoked = false
await p.getByRole('button', { name: /^(Connecter un stockage|Connect a storage)$/ }).click()
await dialog.getByRole('radio', { name: 'OpenCloud' }).check()
await dialog.getByRole('textbox').nth(0).fill(`${cloud.state.base}/remote.php/dav/files/alice`)
await dialog.getByRole('textbox').nth(1).fill('alice@cloud.test')
await dialog.locator('input[type=password]').fill('app-password')
await button(/^(Connecter|Connect)$/).click()
await p.locator('.dialog-wrap').waitFor({ state: 'detached' })
ok('service choisi affiché dans les réglages', (await account.innerText()).includes('OpenCloud'))
await account.getByRole('button', { name: /^(Reconnecter|Reconnect)$/ }).click()
ok('reconnexion : seul le jeton est à saisir', (await dialog.getByRole('textbox').nth(1).inputValue()) === 'alice@cloud.test' && (await dialog.locator('input[type=password]').inputValue()) === '')
await p.keyboard.press('Escape')
await p.locator('.dialog-wrap').waitFor({ state: 'detached' })

// Administration : ce qui manque pour Google Drive, et l'adresse à déclarer chez Google.
const google = p.locator('#google-drive')
for (const [code, detail] of [['google_drive_half', 'GOOGLE_DRIVE_CLIENT_SECRET'], ['google_drive_refused', 'invalid_client'], ['google_drive_ok', '']]) {
  await p.route('**/api/admin/google-drive', (route) => route.fulfill({ json: { code, detail, redirect_uri: 'https://looty.example.org/google-drive' } }))
  if (code === 'google_drive_half') await p.goto(`${B}/w/${WS}/settings/admin-instance#google-drive`, { waitUntil: 'networkidle' })
  else await google.getByRole('button', { name: /^(Vérifier|Check)$/ }).click()
  ok(`administration : ${code}`, await google.locator(`[data-code=${code}]`, { hasText: detail }).waitFor().then(() => true, () => false))
  if (code === 'google_drive_half') await shot('admin')
}
ok('adresse de redirection affichée', await google.getByText('https://looty.example.org/google-drive').isVisible())

ok('aucune erreur JS', errors.length === 0, errors.join(' | '))
await browser.close()
cloud.stop()
