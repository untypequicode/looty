// Palette de recherche : un clic à côté la ferme, un clic dedans non, Échap toujours.
import { B, WS, OUT, ok, launch, login, api } from '../lib/index.mjs'
const { browser, page: p, errors } = await launch(1400, 950)
await login(p)
await p.goto(`${B}/w/${WS}`, { waitUntil: 'networkidle' })

const input = p.locator('.cmd-search input')
const open = async () => { await p.keyboard.press('Control+k'); await input.waitFor() }
const closed = () => input.waitFor({ state: 'detached', timeout: 3000 }).then(() => true, () => false)

await open()
ok('no header above the search field', await p.locator('.dialog-header').count() === 0)
await p.screenshot({ path: OUT + 'command-palette.png' })
await p.locator('.cmd-group-title').first().click()
await p.waitForTimeout(400)
ok('a click inside keeps it open', await input.count() === 1)
await p.mouse.click(1300, 60) // loin des notifications, en bas à droite
ok('a click beside closes it', await closed())

await open()
await p.keyboard.press('Escape')
ok('Escape closes it', await closed())

// Écrans de l'espace, changement d'espace et de thème.
const items = () => p.locator('.cmd-item').allInnerTexts()
await open()
await input.fill('drive')
ok('a screen of the workspace is found', (await items()).some((x) => /Drive/.test(x)))
const other = `Palette ${Date.now()}`
const { workspace } = await api(p, '/api/workspaces', 'POST', { name: other })
await api(p, `/api/workspaces/${workspace.id}/prefs`, 'PATCH', { modes: { docs: 'read', boards: 'read', calendar: 'read' }, modesChosen: true })
await p.reload({ waitUntil: 'networkidle' })

await open()
await input.fill('theme')
await p.locator('.cmd-item', { hasText: /Changer de thème|Change theme/ }).click()
ok('the ten themes are listed', await p.locator('.cmd-item .cmd-swatch').count() === 10)
await p.screenshot({ path: OUT + 'command-palette-themes.png' })
await input.fill('sumi')
await p.keyboard.press('Enter')
await p.waitForFunction(() => document.documentElement.dataset.look === 'sumi')
ok('the chosen theme is applied', true)
await api(p, `/api/workspaces/${WS}/prefs`, 'PATCH', { theme: null })

await open()
await input.fill('switch')
await p.locator('.cmd-item', { hasText: /Changer d’espace|Switch workspace/ }).click()
await p.keyboard.press('Backspace')
ok('Backspace goes back to every command', await p.locator('.cmd-item', { hasText: /Changer d’espace|Switch workspace/ }).count() === 1)
await input.fill(other)
await p.keyboard.press('Enter')
await p.waitForURL(`${B}/w/${workspace.id}`)
ok('a workspace opens from the keyboard', true)
await api(p, `/api/workspaces/${workspace.id}`, 'DELETE')

ok('no page errors', errors.length === 0, errors.join(' | '))
await browser.close()
