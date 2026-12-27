<script setup lang="ts">
import { ChevronLeft, AtSign, UserRound, SlidersHorizontal, KeyRound, CalendarSync, Bell, Mail, Building2, Users, LayoutDashboard, UserCog, Building, ShieldCheck, Server, Menu, HardDrive, ChartLine, Globe, Archive, Bot, DatabaseBackup, Activity, LayoutTemplate, Webhook, Stethoscope, BookOpen, ExternalLink, Laptop, Github, Plug } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useAuth } from '~/composables/useAuth'
import { useI18n, currentLocale } from '~/composables/useI18n'
import { useShortcuts } from '~/composables/useShortcuts'

const route = useRoute()
const { wsId, workspace, isAdmin } = useWorkspace()
const { user } = useAuth()
const { t } = useI18n()
const navOpen = ref(false)
const personal = computed(() => !!workspace.data.value?.personal)
watch(() => route.fullPath, () => (navOpen.value = false))

// Tunnels PC : l'entrée n'existe que si l'administrateur a activé la fonction (LOOTY_TUNNELS).
const { data: tunnelsInfo } = useQuery({ queryKey: ['tunnels'], queryFn: () => api<{ enabled: boolean }>('/api/tunnels', { silent: true }), staleTime: 60_000 })
const tunnelsOn = computed(() => !!tunnelsInfo.value?.enabled)

const groups = computed(() => [
  {
    title: t('settings.groups.account'),
    items: [
      { key: 'profile', label: t('settings.nav.profile'), icon: UserRound },
      { key: 'preferences', label: t('settings.nav.preferences'), icon: SlidersHorizontal },
      { key: 'security', label: t('settings.nav.security'), icon: KeyRound },
      { key: 'notifications', label: t('settings.nav.notifications'), icon: Bell },
      { key: 'calendars', label: t('settings.nav.calendars'), icon: CalendarSync },
      { key: 'ai', label: t('ai.settings.title'), icon: Bot },
      { key: 'mcp', label: t('mcp.title'), icon: Plug },
      ...(tunnelsOn.value ? [{ key: 'tunnels', label: t('tunnel.nav'), icon: Laptop }] : []),
      { key: 'data', label: t('data.nav'), icon: DatabaseBackup },
    ],
  },
  {
    title: personal.value ? t('personal.title') : workspace.data.value?.name ?? t('settings.groups.workspace'),
    // Espace perso : la personne y est seule, pas de membres, groupes ni rôles.
    items: personal.value
      ? [{ key: 'workspace', label: t('settings.nav.general'), icon: Building2 }]
      : [
          { key: 'workspace', label: t('settings.nav.general'), icon: Building2 },
          { key: 'my-space', label: t('access.mySpace'), icon: UserCog },
          { key: 'members', label: t('settings.nav.members'), icon: Users },
          { key: 'groups', label: t('memberGroups.title'), icon: AtSign },
          { key: 'roles', label: t('rolesUi.title'), icon: ShieldCheck },
          ...(isAdmin.value
            ? [
                { key: 'templates', label: t('tpl.nav'), icon: LayoutTemplate },
                { key: 'webhooks', label: t('integ.hooks.nav'), icon: Webhook },
                { key: 'space-overview', label: t('insights.spaceOverview'), icon: ChartLine },
              ]
            : []),
        ],
  },
  ...(user.value?.is_super_admin
    ? [{
        title: t('settings.groups.admin'),
        items: [
          { key: 'admin', label: t('settings.nav.overview'), icon: LayoutDashboard },
          { key: 'admin-users', label: t('settings.nav.users'), icon: UserCog },
          { key: 'admin-workspaces', label: t('settings.nav.workspaces'), icon: Building },
          { key: 'admin-auth', label: t('settings.nav.auth'), icon: ShieldCheck },
          { key: 'admin-email', label: t('settings.nav.email'), icon: Mail },
          { key: 'admin-analytics', label: t('insights.title'), icon: ChartLine },
          { key: 'admin-links', label: t('links.title'), icon: Globe },
          { key: 'admin-backups', label: t('backups.title'), icon: Archive },
          { key: 'admin-storage', label: t('storage.title'), icon: HardDrive },
          { key: 'admin-status', label: t('adminStatus.title'), icon: Activity },
          { key: 'admin-instance', label: t('settings.nav.instance'), icon: Server },
          { key: 'admin-local', label: t('localAdmin.title'), icon: KeyRound },
          { key: 'admin-doctor', label: t('doctor.title'), icon: Stethoscope },
          { key: 'admin-sharing', label: t('adminSharing.title'), icon: Users },
          { key: 'admin-github', label: t('github.title'), icon: Github },
        ],
      }]
    : []),
])
// Aide : la documentation du site officiel, dans la langue de l'interface (le guide d'hébergement : administrateurs).
const docs = computed(() => {
  const base = `https://looty.untypequicode.fr${currentLocale() === 'fr' ? '/fr' : ''}/docs/`
  return [{ href: `${base}use/`, label: t('settings.help.guide') }, ...(user.value?.is_super_admin ? [{ href: `${base}host/`, label: t('settings.help.host') }] : [])]
})
const current = computed(() => (route.params.section as string) || 'profile')

useShortcuts([{ keys: 'escape', handler: () => { if (document.querySelector('[role=dialog]')) return false; navigateTo(links.home(wsId.value)) } }])
</script>

<template>
  <div class="st-app">
    <Transition name="fade"><div v-if="navOpen" class="st-overlay" @click="navOpen = false" /></Transition>
    <nav class="st-nav sidebar" :class="{ open: navOpen }" :aria-label="t('nav.settings')">
      <NuxtLink :to="links.home(wsId)" class="st-back sb-item"><ChevronLeft :size="16" class="sb-icon" /> <span class="sb-label">{{ t('settings.backToApp') }}</span></NuxtLink>
      <section v-for="g in groups" :key="g.title" class="st-group">
        <div class="st-group-title sb-section-title truncate">{{ g.title }}</div>
        <NuxtLink
          v-for="i in g.items" :key="i.key" :to="links.settings(wsId, i.key)" class="st-item sb-item" :class="{ active: current === i.key }"
          :aria-current="current === i.key ? 'page' : undefined"
        >
          <component :is="i.icon" :size="15" class="sb-icon" /> <span class="sb-label truncate">{{ i.label }}</span>
        </NuxtLink>
      </section>
      <section class="st-group">
        <div class="st-group-title sb-section-title truncate">{{ t('settings.help.title') }}</div>
        <a v-for="d in docs" :key="d.href" :href="d.href" target="_blank" rel="noopener" class="st-item sb-item">
          <BookOpen :size="15" class="sb-icon" /> <span class="sb-label truncate">{{ d.label }}</span> <ExternalLink :size="12" class="st-ext" />
        </a>
      </section>
    </nav>
    <main class="st-main">
      <button class="st-menu" @click="navOpen = true"><Menu :size="18" /> {{ t('nav.settings') }}</button>
      <slot />
      <AppAndroidBanner />
    </main>
  </div>
</template>

<style scoped>
/* Même grammaire que la barre latérale de l'app (.sidebar, .sb-item, .sb-icon, .sb-label) : les signatures des thèmes s'y appliquent aussi. */
.st-app { display: grid; grid-template-columns: var(--sidebar-w) minmax(0, 1fr); height: calc(100dvh - var(--demo-banner-h, 0px)); background: var(--bg); }
.st-nav { display: flex; flex-direction: column; gap: 1px; background: var(--bg-sidebar); color: var(--text); border-right: 1px solid var(--border); padding: calc(10px + var(--safe-top)) 8px 24px; overflow-y: auto; }
.st-group { display: flex; flex-direction: column; gap: 1px; }
.st-group + .st-group, .st-back + .st-group { margin-top: 14px; }
.st-group-title { height: 26px; display: flex; align-items: center; padding: 0 9px; font-size: 11px; font-weight: 600; color: var(--text-3); }
.sb-item { position: relative; display: flex; align-items: center; gap: 9px; width: 100%; height: 30px; padding: 0 9px; border-radius: var(--r-md); color: var(--text-2); font-size: var(--fs-md); font-weight: 500; transition: background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease); }
.sb-item:hover { background: var(--bg-hover); color: var(--text); }
.sb-item.active { background: var(--bg-active); color: var(--text); }
.sb-item:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.sb-icon { flex: none; color: var(--text-3); }
.sb-item.active .sb-icon, .sb-item:hover .sb-icon { color: var(--text-2); }
.sb-label { flex: 1; min-width: 0; }
.st-ext { flex: none; color: var(--text-3); }
.st-main { overflow-y: auto; min-width: 0; }
.st-menu { display: none; }
.st-overlay { display: none; }
@media (pointer: coarse) {
  .sb-item { height: 38px; font-size: var(--fs-lg); }
}
@media (max-width: 767px) {
  .st-app { grid-template-columns: minmax(0, 1fr); }
  .st-nav { position: fixed; inset: 0 auto 0 0; width: min(84vw, 290px); z-index: 50; transform: translateX(-100%); transition: transform var(--dur-slow) var(--ease-out); box-shadow: var(--shadow-lg); }
  .st-nav.open { transform: none; }
  .st-overlay { display: block; position: fixed; inset: 0; z-index: 40; background: var(--bg-overlay); }
  .st-menu { position: sticky; top: 0; z-index: 2; display: flex; align-items: center; gap: 8px; height: calc(48px + var(--safe-top)); padding: var(--safe-top) 16px 0; background: var(--bg); color: var(--text-2); font-weight: 500; border-bottom: 1px solid var(--border); width: 100%; }
  .sb-item { height: 40px; }
}
@media (prefers-reduced-motion: reduce) {
  .st-nav { transition: none; }
}
</style>
