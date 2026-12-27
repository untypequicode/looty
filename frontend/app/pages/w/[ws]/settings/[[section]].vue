<script setup lang="ts">
import { ShieldAlert } from 'lucide-vue-next'
import type { Component } from 'vue'
import { useAuth } from '~/composables/useAuth'
import { useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { motion } from '~/composables/useMotion'
import Profile from '~/components/settings/Profile.vue'
import Preferences from '~/components/settings/Preferences.vue'
import Security from '~/components/settings/Security.vue'
import Calendars from '~/components/settings/Calendars.vue'
import AiConnections from '~/components/settings/AiConnections.vue'
import Notifications from '~/components/settings/Notifications.vue'
import AdminEmail from '~/components/settings/AdminEmail.vue'
import AdminStorage from '~/components/settings/AdminStorage.vue'
import Workspace from '~/components/settings/Workspace.vue'
import Members from '~/components/settings/Members.vue'
import Roles from '~/components/settings/Roles.vue'
import Groups from '~/components/settings/Groups.vue'
import MySpace from '~/components/settings/MySpace.vue'
import SpaceOverview from '~/components/settings/SpaceOverview.vue'
import AdminInsightsPage from '~/components/settings/AdminInsights.vue'
import AdminBackups from '~/components/settings/AdminBackups.vue'
import PublicLinks from '~/components/settings/PublicLinks.vue'
import AdminOverview from '~/components/settings/AdminOverview.vue'
import AdminUsers from '~/components/settings/AdminUsers.vue'
import AdminWorkspaces from '~/components/settings/AdminWorkspaces.vue'
import AdminAuth from '~/components/settings/AdminAuth.vue'
import AdminInstance from '~/components/settings/AdminInstance.vue'
import AccountData from '~/components/settings/AccountData.vue'
import AdminStatus from '~/components/settings/AdminStatus.vue'
import Webhooks from '~/components/settings/Webhooks.vue'
import Mcp from '~/components/settings/Mcp.vue'
import Tunnels from '~/components/settings/Tunnels.vue'
import Templates from '~/components/settings/Templates.vue'
import AdminLocal from '~/components/settings/AdminLocal.vue'
import AdminDoctor from '~/components/settings/AdminDoctor.vue'
import AdminSharing from '~/components/settings/AdminSharing.vue'
import AdminGithub from '~/components/settings/AdminGithub.vue'

definePageMeta({ layout: 'settings' })

const route = useRoute()
const { user } = useAuth()
const { t } = useI18n()
const SECTIONS: Record<string, { comp: Component; title: string; admin?: boolean }> = {
  profile: { comp: Profile, title: 'settings.nav.profile' },
  preferences: { comp: Preferences, title: 'settings.nav.preferences' },
  security: { comp: Security, title: 'settings.nav.security' },
  notifications: { comp: Notifications, title: 'settings.nav.notifications' },
  data: { comp: AccountData, title: 'data.nav' },
  calendars: { comp: Calendars, title: 'settings.nav.calendars' },
  ai: { comp: AiConnections, title: 'ai.settings.title' },
  mcp: { comp: Mcp, title: 'mcp.title' },
  tunnels: { comp: Tunnels, title: 'tunnel.nav' },
  workspace: { comp: Workspace, title: 'settings.nav.general' },
  members: { comp: Members, title: 'settings.nav.members' },
  groups: { comp: Groups, title: 'memberGroups.title' },
  roles: { comp: Roles, title: 'rolesUi.title' },
  templates: { comp: Templates, title: 'tpl.title' },
  webhooks: { comp: Webhooks, title: 'integ.hooks.title' },
  'my-space': { comp: MySpace, title: 'access.mySpace' },
  'space-overview': { comp: SpaceOverview, title: 'insights.spaceOverview' },
  'admin-analytics': { comp: AdminInsightsPage, title: 'insights.title', admin: true },
  'admin-links': { comp: PublicLinks, title: 'links.title', admin: true },
  'admin-backups': { comp: AdminBackups, title: 'backups.title', admin: true },
  admin: { comp: AdminOverview, title: 'settings.nav.overview', admin: true },
  'admin-users': { comp: AdminUsers, title: 'settings.nav.users', admin: true },
  'admin-workspaces': { comp: AdminWorkspaces, title: 'settings.nav.workspaces', admin: true },
  'admin-auth': { comp: AdminAuth, title: 'settings.nav.auth', admin: true },
  'admin-email': { comp: AdminEmail, title: 'settings.nav.email', admin: true },
  'admin-storage': { comp: AdminStorage, title: 'storage.title', admin: true },
  'admin-status': { comp: AdminStatus, title: 'adminStatus.title', admin: true },
  'admin-instance': { comp: AdminInstance, title: 'settings.nav.instance', admin: true },
  'admin-local': { comp: AdminLocal, title: 'localAdmin.title', admin: true },
  'admin-doctor': { comp: AdminDoctor, title: 'doctor.title', admin: true },
  'admin-sharing': { comp: AdminSharing, title: 'adminSharing.title', admin: true },
  'admin-github': { comp: AdminGithub, title: 'github.title', admin: true },
}
// Sections qui chargent le serveur ou sortent vers l'extérieur : indisponibles dans la démo.
const DEMO_LOCKED = new Set(['notifications', 'calendars', 'ai', 'mcp', 'tunnels'])
const key = computed(() => ((route.params.section as string) in SECTIONS ? (route.params.section as string) : 'profile'))
const section = computed(() => SECTIONS[key.value]!)
const ACCOUNT = new Set(['profile', 'preferences', 'security', 'notifications', 'data', 'calendars', 'ai', 'mcp', 'tunnels'])
const { workspace } = useWorkspace()
// Ligne discrète sous le titre : à quoi s'applique la page (le compte, l'espace ouvert ou toute l'instance).
const scope = computed(() => (section.value.admin ? t('settings.groups.admin') : ACCOUNT.has(key.value) ? t('settings.groups.account') : workspace.data.value?.personal ? t('personal.title') : (workspace.data.value?.name ?? t('settings.groups.workspace'))))
const allowed = computed(() => !section.value.admin || !!user.value?.is_super_admin)

const root = ref<HTMLElement | null>(null)
watch(key, () => nextTick(() => root.value && motion.stagger(root.value.querySelectorAll('.ss'), { y: 8, each: 0.05 })), { immediate: true })
useHead({ title: () => `${t(section.value.title)} · ${t('nav.settings')}` })
</script>

<template>
  <div ref="root" class="settings-page">
    <header class="settings-head">
      <h1 class="settings-title">{{ t(section.title) }}</h1>
      <p class="settings-meta">{{ scope }}</p>
    </header>
    <AppDemoLock v-if="allowed" :when="DEMO_LOCKED.has(key)"><component :is="section.comp" :key="key" /></AppDemoLock>
    <UiEmpty v-else :icon="ShieldAlert" :title="t('errors.forbidden')" />
  </div>
</template>

<style scoped>
.settings-page { max-width: 880px; margin: 0 auto; padding: 36px 40px 96px; }
.settings-head { margin: 0 0 28px; }
.settings-title { margin: 0; font-family: var(--font-display); font-size: 28px; font-weight: 600; letter-spacing: -0.02em; line-height: 1.15; color: var(--text); text-wrap: balance; }
.settings-meta { margin: 6px 0 0; color: var(--text-2); font-size: var(--fs-md); }
@media (max-width: 639px) {
  .settings-page { padding: 22px 14px 64px; }
  .settings-head { margin-bottom: 20px; }
  .settings-title { font-size: 22px; }
}
</style>
