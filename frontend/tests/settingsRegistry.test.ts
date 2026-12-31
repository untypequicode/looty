import test from 'node:test'
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { SETTINGS_ENTRIES, SETTINGS_ITEMS, searchSettings, settingsPath, settingsRedirect } from '../app/utils/settingsRegistry.ts'

const all = { admin: true, superAdmin: true, personal: false, tunnels: true }

test('every identifier is an address of its own', () => {
  const ids = [...SETTINGS_ENTRIES.flatMap((e) => [e.id, ...(e.tabs ?? []).map((t) => t.id)]), ...SETTINGS_ITEMS.map((i) => i.id)]
  assert.deepEqual(ids.filter((id, i) => ids.indexOf(id) !== i), [])
})

test('every setting listed exists on a page', () => {
  const dir = new URL('../app/components/settings/', import.meta.url)
  const source = readdirSync(dir).map((f) => readFileSync(new URL(f, dir), 'utf8')).join('\n')
  assert.deepEqual(SETTINGS_ITEMS.filter((i) => !source.includes(` anchor="${i.id}"`)).map((i) => i.id), [])
})

test('an identifier leads to its entry, tab or row', () => {
  assert.equal(settingsPath('team'), 'team')
  assert.equal(settingsPath('members'), 'team')
  assert.equal(settingsPath('roles'), 'team?tab=roles')
  assert.equal(settingsPath('drive'), 'tools#drive')
  assert.equal(settingsPath('github-account'), 'connections?tab=services#github-account')
  assert.equal(settingsPath('unknown'), 'profile')
})

test('addresses from before the grouping still lead somewhere', () => {
  const to = (a: string, q = {}, h = '') => settingsRedirect(a, q, h)
  // Toutes les adresses de la version 0.131.
  for (const [old, now] of Object.entries({
    security: 'profile#security', calendars: 'connections', ai: 'connections?tab=ai', mcp: 'connections?tab=mcp', tunnels: 'data#tunnels',
    members: 'team', groups: 'team?tab=groups', roles: 'team?tab=roles', 'my-space': 'team?tab=my-space',
    webhooks: 'integrations', 'space-overview': 'integrations?tab=space-overview',
    'admin-status': 'admin?tab=admin-status', 'admin-doctor': 'admin?tab=admin-doctor', 'admin-analytics': 'admin?tab=admin-analytics',
    'admin-workspaces': 'admin-users?tab=admin-workspaces', 'admin-sharing': 'admin-users?tab=admin-sharing', 'admin-links': 'admin-users?tab=admin-links',
    'admin-local': 'admin-auth?tab=admin-local', 'admin-email': 'admin-services', 'admin-storage': 'admin-services?tab=admin-storage',
    'admin-backups': 'admin-services?tab=admin-backups', 'admin-github': 'admin-services?tab=admin-github',
  })) assert.equal(to(old), now, old)
  for (const same of ['profile', 'preferences', 'notifications', 'data', 'workspace', 'templates', 'admin', 'admin-users', 'admin-auth', 'admin-instance']) assert.equal(to(same), null, same)
  assert.equal(to('workspace', {}, '#diagram-styles'), 'tools#diagram-styles')
  assert.equal(to('admin-github', { github: 'created' }), 'admin-services?github=created&tab=admin-github')
})

test('a new address is left alone', () => {
  assert.equal(settingsRedirect('team', { tab: 'roles' }, ''), null)
  assert.equal(settingsRedirect('tools', {}, '#diagram-styles'), null)
  assert.equal(settingsRedirect('connections', { tab: 'services' }, '#mail-tasks'), null)
  assert.equal(settingsRedirect('profile', {}, '#somewhere'), null)
})

test('search finds a setting by any of its words and hides what the person cannot reach', () => {
  const t = (k: string) => ({ 'settings.latex.title': 'Macros LaTeX', 'settings.nav.team': 'Équipe et accès', 'rolesUi.title': 'Rôles' })[k] ?? k
  assert.equal(searchSettings('latex', all, t)[0]!.id, 'latex')
  assert.equal(searchSettings('préambule formules', all, t)[0]!.id, 'latex')
  assert.equal(searchSettings('ROLES', all, t)[0]!.id, 'roles')
  assert.ok(searchSettings('sauvegarde', all, t).some((h) => h.id === 'backup-schedule'))
  assert.ok(!searchSettings('sauvegarde', { ...all, superAdmin: false }, t).some((h) => h.id === 'backup-schedule'))
  assert.ok(!searchSettings('roles', { ...all, personal: true }, t).length)
})
