import { fold } from './fold.ts'

/**
 * Réglages : entrées du menu, onglets et réglages un par un. Le menu, la recherche (réglages et Ctrl K),
 * les liens de l'application et les anciennes adresses lisent cette liste.
 *
 * Un `id` est aussi une adresse : `/settings/<id>` mène à l'entrée, à l'onglet ou au réglage.
 * Ne pas en renommer : des e-mails, l'application Android et des favoris y mènent.
 */
export type SettingsScope = 'device' | 'account' | 'member' | 'workspace' | 'instance'
export interface SettingsContext {
  /** Administre l'espace ouvert. */
  admin: boolean
  superAdmin: boolean
  /** Espace perso : la personne y est seule. */
  personal: boolean
  tunnels: boolean
}
type When = (c: SettingsContext) => boolean
export interface SettingsTab { id: string; label: string; scope?: SettingsScope }
export interface SettingsEntry { id: string; group: 'account' | 'space' | 'admin'; label: string; scope: SettingsScope; tabs?: SettingsTab[]; when?: When; keywords?: string }
export interface SettingsItem {
  /** Ancre de la ligne ou de la section (`anchor` de SettingsRow et SettingsSection). */
  id: string
  /** Entrée ou onglet où elle se trouve. */
  in: string
  label: string
  keywords?: string
  scope?: SettingsScope
  when?: When
}

const team: When = (c) => !c.personal
const teamAdmin: When = (c) => c.admin && !c.personal
const wsAdmin: When = (c) => c.admin
const root: When = (c) => c.superAdmin

export const SETTINGS_ENTRIES: SettingsEntry[] = [
  { id: 'profile', group: 'account', scope: 'account', label: 'settings.nav.profileSecurity', keywords: 'compte account profil profile' },
  { id: 'preferences', group: 'account', scope: 'account', label: 'settings.nav.comfort', keywords: 'préférences preferences réglages' },
  { id: 'notifications', group: 'account', scope: 'account', label: 'settings.nav.notifications' },
  {
    id: 'connections', group: 'account', scope: 'account', label: 'settings.nav.connections', keywords: 'intégrations integrations comptes services nextcloud webdav google drive fichiers files',
    tabs: [{ id: 'calendars', label: 'settings.nav.calendars' }, { id: 'services', label: 'settings.nav.services' }, { id: 'external-storage', label: 'extStorage.title' }, { id: 'ai', label: 'ai.settings.title' }, { id: 'mcp', label: 'mcp.title' }],
  },
  { id: 'data', group: 'account', scope: 'account', label: 'settings.nav.dataAdvanced' },

  { id: 'workspace', group: 'space', scope: 'workspace', label: 'settings.nav.generalLook', keywords: 'espace workspace' },
  { id: 'tools', group: 'space', scope: 'workspace', label: 'settings.nav.spaceTools', keywords: 'modules extensions' },
  {
    id: 'team', group: 'space', scope: 'workspace', label: 'settings.nav.team', when: team,
    tabs: [{ id: 'members', label: 'settings.nav.members' }, { id: 'groups', label: 'memberGroups.title' }, { id: 'roles', label: 'rolesUi.title' }, { id: 'my-space', label: 'access.mySpace', scope: 'member' }],
  },
  { id: 'templates', group: 'space', scope: 'workspace', label: 'settings.nav.templates' },
  {
    id: 'integrations', group: 'space', scope: 'workspace', label: 'settings.nav.integrations', when: teamAdmin,
    tabs: [{ id: 'webhooks', label: 'integ.hooks.nav' }, { id: 'space-overview', label: 'insights.usage' }, { id: 'space-links', label: 'links.title' }],
  },

  {
    id: 'admin', group: 'admin', scope: 'instance', label: 'settings.nav.health', when: root, keywords: 'administration',
    tabs: [{ id: 'admin-home', label: 'settings.nav.overview' }, { id: 'admin-status', label: 'adminStatus.title' }, { id: 'admin-doctor', label: 'doctor.title' }, { id: 'admin-analytics', label: 'insights.title' }],
  },
  {
    id: 'admin-users', group: 'admin', scope: 'instance', label: 'settings.nav.people', when: root,
    tabs: [{ id: 'admin-people', label: 'settings.nav.users' }, { id: 'admin-workspaces', label: 'settings.nav.workspaces' }, { id: 'admin-sharing', label: 'adminSharing.title' }, { id: 'admin-links', label: 'links.title' }],
  },
  {
    id: 'admin-auth', group: 'admin', scope: 'instance', label: 'settings.nav.auth', when: root, keywords: 'connexion login',
    tabs: [{ id: 'admin-providers', label: 'settings.nav.providers' }, { id: 'admin-local', label: 'localAdmin.title' }],
  },
  {
    id: 'admin-services', group: 'admin', scope: 'instance', label: 'settings.nav.servicesStorage', when: root,
    tabs: [{ id: 'admin-email', label: 'settings.nav.email' }, { id: 'admin-storage', label: 'storage.title' }, { id: 'admin-backups', label: 'backups.title' }, { id: 'admin-github', label: 'github.title' }],
  },
  { id: 'admin-instance', group: 'admin', scope: 'instance', label: 'settings.nav.instance', when: root },
]

export const SETTINGS_ITEMS: SettingsItem[] = [
  { id: 'name', in: 'profile', label: 'settings.profile.name', keywords: 'prénom first name pseudo' },
  { id: 'avatar', in: 'profile', label: 'settings.profile.avatar', keywords: 'image avatar picture' },
  { id: 'security', in: 'profile', label: 'settings.security.accounts', keywords: 'sécurité security oauth sso connexion login google' },
  { id: 'password', in: 'profile', label: 'local.sec.password', keywords: 'mot de passe password changer' },
  { id: 'two-factor', in: 'profile', label: 'local.sec.totp', keywords: '2fa totp double authentification authenticator' },
  { id: 'tokens', in: 'profile', label: 'settings.security.tokens', keywords: 'api jeton token clé key développeur developer' },

  { id: 'mode', in: 'preferences', label: 'settings.theme', scope: 'device', keywords: 'sombre clair dark light nuit night mode' },
  { id: 'theme', in: 'preferences', label: 'appearance.accountTitle', keywords: 'thème theme couleur color accent apparence appearance look nocturne sumi' },
  { id: 'theme-here', in: 'preferences', label: 'appearance.hereTitle', scope: 'member', keywords: 'thème theme couleur color accent apparence espace' },
  { id: 'language', in: 'preferences', label: 'settings.prefs.language', keywords: 'langue language français english anglais' },
  { id: 'timezone', in: 'preferences', label: 'settings.prefs.timezone', keywords: 'heure time zone fuseau' },
  { id: 'sidebar', in: 'preferences', label: 'sidebarLayout.customize', scope: 'member', keywords: 'barre latérale menu outils épingler sidebar tools pin' },
  { id: 'sidebar-hidden', in: 'preferences', label: 'settings.prefs.compactSidebar', scope: 'device', keywords: 'barre latérale replier collapse hide' },
  { id: 'tabs', in: 'preferences', label: 'tabs.show', scope: 'device', keywords: 'onglets tabs écran partagé split' },
  { id: 'presence', in: 'preferences', label: 'presence.share', scope: 'device', keywords: 'présence confidentialité privacy position curseur' },
  { id: 'toolbar', in: 'preferences', label: 'toolbar.customizeTitle', keywords: 'barre mise en forme formatting éditeur editor' },
  { id: 'spelling', in: 'preferences', label: 'spell.title', keywords: 'orthographe spell check correcteur dictionnaire' },

  { id: 'notify-email', in: 'notifications', label: 'settings.notify.emailLabel', keywords: 'mail e-mail alerte' },
  { id: 'notify-push', in: 'notifications', label: 'settings.notify.pushLabel', scope: 'device', keywords: 'push navigateur browser alerte' },
  { id: 'notify-events', in: 'notifications', label: 'settings.notify.events', keywords: 'mention assignation commentaire événements' },
  { id: 'notify-devices', in: 'notifications', label: 'settings.notify.devices', keywords: 'appareils téléphone phone' },
  { id: 'reminder', in: 'notifications', label: 'settings.prefs.defaultReminder', keywords: 'rappel reminder échéance due' },

  { id: 'calendar-feeds', in: 'calendars', label: 'settings.feeds.title', keywords: 'ics ical abonnement flux export' },
  { id: 'caldav-server', in: 'calendars', label: 'settings.davServer.title', keywords: 'caldav téléphone phone thunderbird' },
  { id: 'caldav-accounts', in: 'calendars', label: 'settings.caldav.syncTitle', keywords: 'google agenda outlook apple nextcloud icloud synchroniser' },
  { id: 'mailboxes', in: 'services', label: 'settings.mailboxes.title', keywords: 'imap gmail outlook courrier e-mail mail' },
  { id: 'github-account', in: 'services', label: 'settings.nav.githubAccount', keywords: 'git issues dépôt repository' },
  { id: 'mail-tasks', in: 'services', label: 'mailIntake.title', keywords: 'e-mail tâche transférer forward' },

  { id: 'tunnels', in: 'data', label: 'tunnel.nav', keywords: 'jupyter ollama ordinateur pc computer', when: (c) => c.tunnels },
  { id: 'export-account', in: 'data', label: 'data.exportTitle', keywords: 'exporter télécharger archive rgpd gdpr download' },
  { id: 'delete-account', in: 'data', label: 'data.deleteTitle', keywords: 'supprimer compte delete account' },

  { id: 'space-name', in: 'workspace', label: 'workspace.name', keywords: 'renommer rename', when: team },
  { id: 'trash', in: 'workspace', label: 'trash.retention', keywords: 'corbeille durée conservation', when: wsAdmin },
  { id: 'space-theme', in: 'workspace', label: 'appearance.wsSection', keywords: 'thème theme couleur color accent' },
  { id: 'leave', in: 'workspace', label: 'settings.ws.leave', scope: 'member', keywords: 'quitter partir', when: team },
  { id: 'delete-space', in: 'workspace', label: 'settings.ws.delete', keywords: 'supprimer effacer delete', when: teamAdmin },

  { id: 'moodle', in: 'tools', label: 'moodle.settingLabel', keywords: 'moodle cours université lms', when: wsAdmin },
  { id: 'drive', in: 'tools', label: 'drive.title', keywords: 'fichiers files quota durée stockage storage', when: wsAdmin },
  { id: 'latex', in: 'tools', label: 'settings.latex.title', keywords: 'formules maths préambule macros preamble' },
  { id: 'diagram-styles', in: 'tools', label: 'diagrams.settingsTitle', keywords: 'mermaid schéma graphe diagram couleurs' },

  { id: 'invites', in: 'members', label: 'settings.members.invites', keywords: 'inviter lien invitation invite link', when: team },
  { id: 'edit-modes', in: 'my-space', label: 'access.modesTitle', scope: 'member', keywords: 'lecture seule modifier verrou read only edit lock', when: team },
  { id: 'group-tasks', in: 'my-space', label: 'access.groupTasks', scope: 'member', keywords: 'tâche collective validation', when: team },

  { id: 'import', in: 'templates', label: 'transfer.importTitle', keywords: 'notion obsidian trello docmost importer markdown csv word' },
  { id: 'export', in: 'templates', label: 'transfer.exportWorkspace', keywords: 'exporter markdown html pdf' },
  { id: 'export-space', in: 'templates', label: 'data.exportSpaceTitle', keywords: 'archive sauvegarde backup zip', when: teamAdmin },
  { id: 'own-templates', in: 'templates', label: 'tpl.nav', keywords: 'modèle template', when: teamAdmin },

  { id: 'branding', in: 'admin-instance', label: 'settings.instance.branding', keywords: 'nom logo favicon marque', when: root },
  { id: 'signups', in: 'admin-instance', label: 'settings.instance.signups', keywords: 'inscription comptes ouvrir', when: root },
  { id: 'calls', in: 'admin-instance', label: 'settings.instance.calls', keywords: 'appels vidéo visio webrtc', when: root },
  { id: 'mcp-admin', in: 'admin-instance', label: 'mcp.admin.title', keywords: 'mcp claude ia ai', when: root },
  { id: 'google-drive', in: 'admin-instance', label: 'extStorage.admin.nav', keywords: 'google drive fichiers files stockage storage', when: root },
  { id: 'tunnels-admin', in: 'admin-instance', label: 'settings.instance.tunnels', keywords: 'jupyter ollama pc', when: root },
  { id: 'portals-admin', in: 'admin-instance', label: 'portal.links.title', keywords: 'portail css domaine site', when: root },
  { id: 'latex-admin', in: 'admin-instance', label: 'settings.instance.latex', keywords: 'tex paquets packages', when: root },
  { id: 'defaults', in: 'admin-instance', label: 'settings.instance.defaults', keywords: 'langue fuseau défaut', when: root },
  { id: 'umami', in: 'admin-instance', label: 'settings.instance.analytics', keywords: 'umami statistiques mesure audience', when: root },
  { id: 'updates', in: 'admin-instance', label: 'updateCheck.title', keywords: 'mise à jour version update', when: root },
  { id: 'backup-schedule', in: 'admin-backups', label: 'backups.scheduleTitle', keywords: 'sauvegarde automatique planification', when: root },
  { id: 'storage-files', in: 'admin-storage', label: 'storage.filesTitle', keywords: 'fichiers disque espace libre', when: root },
]

const holder = (id: string) => SETTINGS_ENTRIES.find((e) => e.id === id || e.tabs?.some((t) => t.id === id))

export interface SettingsPlace { entry: string; tab?: string; anchor?: string }

/** Où mène un identifiant d'entrée, d'onglet ou de réglage ; `null` s'il est inconnu. */
export function settingsPlace(id: string): SettingsPlace | null {
  const entry = holder(id)
  if (entry) return { entry: entry.id, tab: entry.id === id ? entry.tabs?.[0]!.id : id }
  const item = SETTINGS_ITEMS.find((i) => i.id === id)
  return item ? { ...settingsPlace(item.in)!, anchor: id } : null
}

/** Adresse sous `/w/<espace>/settings/`. Le premier onglet n'y figure pas. */
export function settingsPath(id: string): string {
  const p = settingsPlace(id)
  if (!p) return 'profile'
  const first = SETTINGS_ENTRIES.find((e) => e.id === p.entry)!.tabs?.[0]!.id
  return `${p.entry}${p.tab && p.tab !== first ? `?tab=${p.tab}` : ''}${p.anchor ? `#${p.anchor}` : ''}`
}

/**
 * Où renvoyer une adresse d'avant le regroupement (`settings/members`, `settings/workspace#diagram-styles`) ;
 * `null` : l'adresse est la bonne. Les autres paramètres (retour de GitHub) suivent.
 */
export function settingsRedirect(section: string, query: Record<string, string>, hash: string): string | null {
  const here = settingsPlace(section)
  const anchored = hash ? settingsPlace(hash.slice(1)) : null
  const elsewhere = anchored?.anchor && (anchored.entry !== here?.entry || (anchored.tab && anchored.tab !== (query.tab ?? here.tab)))
  const target = elsewhere ? hash.slice(1) : here && here.entry !== section ? section : null
  if (!target) return null
  const [rest, anchor] = settingsPath(target).split('#')
  const [entry, tab] = rest!.split('?')
  const params = new URLSearchParams(query)
  params.delete('tab')
  if (tab) params.set('tab', tab.slice(4))
  const q = params.toString()
  return `${entry}${q ? `?${q}` : ''}${anchor ? `#${anchor}` : hash}`
}

export interface SettingsHit { id: string; label: string; place: string; scope: SettingsScope }

/** Recherche sans casse ni accents : chaque mot doit figurer dans le libellé, le lieu ou les mots-clés. */
export function searchSettings(q: string, c: SettingsContext, t: (k: string) => string): SettingsHit[] {
  const words = fold(q).split(/\s+/).filter(Boolean)
  if (!words.length) return []
  const all = SETTINGS_ENTRIES.filter((e) => e.when?.(c) ?? true).flatMap((e) => {
    const places = [e.id, ...(e.tabs ?? []).map((x) => x.id)]
    return [
      { id: e.id, label: t(e.label), place: '', scope: e.scope, keywords: e.keywords },
      ...(e.tabs ?? []).map((x) => ({ id: x.id, label: t(x.label), place: t(e.label), scope: x.scope ?? e.scope, keywords: '' })),
      ...SETTINGS_ITEMS.filter((i) => places.includes(i.in) && (i.when?.(c) ?? true)).map((i) => {
        const tab = e.tabs?.find((x) => x.id === i.in)
        return { id: i.id, label: t(i.label), place: [t(e.label), tab && t(tab.label)].filter(Boolean).join(' › '), scope: i.scope ?? tab?.scope ?? e.scope, keywords: i.keywords }
      }),
    ]
  })
  return all.flatMap((h) => {
    const label = fold(h.label), rest = fold(`${h.place} ${h.keywords ?? ''}`)
    if (!words.every((w) => label.includes(w) || rest.includes(w))) return []
    const rank = label.startsWith(words[0]!) ? 0 : words.every((w) => label.includes(w)) ? 1 : 2
    return [{ rank, hit: { id: h.id, label: h.label, place: h.place, scope: h.scope } }]
  }).sort((a, b) => a.rank - b.rank).map((x) => x.hit)
}
