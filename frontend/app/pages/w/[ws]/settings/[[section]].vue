<script setup lang="ts">
import { ShieldAlert } from 'lucide-vue-next'
import type { Component } from 'vue'
import { useSettings } from '~/composables/useSettings'
import { SETTINGS_ENTRIES, settingsRedirect, type SettingsContext } from '~/utils/settingsRegistry'
import { links, useWorkspace } from '~/composables/useWorkspace'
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
import GithubAccount from '~/components/settings/GithubAccount.vue'
import MailIntake from '~/components/settings/MailIntake.vue'
import ExternalStorage from '~/components/settings/ExternalStorage.vue'
import Mailboxes from '~/components/settings/Mailboxes.vue'
import ReminderDefault from '~/components/settings/ReminderDefault.vue'
import SpaceTools from '~/components/settings/SpaceTools.vue'
import LatexPreamble from '~/components/settings/LatexPreamble.vue'
import DiagramStyles from '~/components/settings/DiagramStyles.vue'
import Transfer from '~/components/settings/Transfer.vue'
import SpaceLinks from '~/components/settings/SpaceLinks.vue'

definePageMeta({
  layout: 'settings',
  middleware: (to) => {
    const next = settingsRedirect((to.params.section as string) || 'profile', to.query as Record<string, string>, to.hash)
    if (next) return navigateTo(`/w/${to.params.ws}/settings/${next}`, { replace: true })
  },
})

const route = useRoute()
const { t } = useI18n()
/** Blocs de chaque page, par entrée ou par onglet du registre. `locked` : charge le serveur ou sort vers l'extérieur, indisponible dans la démo. */
interface Block { comp: Component; locked?: boolean; when?: (c: SettingsContext) => boolean }
const BLOCKS: Record<string, Block[]> = {
  profile: [{ comp: Profile }, { comp: Security }],
  preferences: [{ comp: Preferences }],
  notifications: [{ comp: Notifications, locked: true }, { comp: ReminderDefault }],
  calendars: [{ comp: Calendars, locked: true }],
  services: [{ comp: Mailboxes }, { comp: GithubAccount }, { comp: MailIntake }],
  'external-storage': [{ comp: ExternalStorage, locked: true }],
  ai: [{ comp: AiConnections, locked: true }],
  mcp: [{ comp: Mcp, locked: true }],
  data: [{ comp: Tunnels, locked: true, when: (c) => c.tunnels }, { comp: AccountData }],
  workspace: [{ comp: Workspace }],
  tools: [{ comp: SpaceTools }, { comp: LatexPreamble }, { comp: DiagramStyles }],
  members: [{ comp: Members }],
  groups: [{ comp: Groups }],
  roles: [{ comp: Roles }],
  'my-space': [{ comp: MySpace }],
  templates: [{ comp: Transfer }, { comp: Templates, when: (c) => c.admin && !c.personal }],
  webhooks: [{ comp: Webhooks }],
  'space-overview': [{ comp: SpaceOverview }],
  'space-links': [{ comp: SpaceLinks }],
  'admin-home': [{ comp: AdminOverview }],
  'admin-status': [{ comp: AdminStatus }],
  'admin-doctor': [{ comp: AdminDoctor }],
  'admin-analytics': [{ comp: AdminInsightsPage }],
  'admin-people': [{ comp: AdminUsers }],
  'admin-workspaces': [{ comp: AdminWorkspaces }],
  'admin-sharing': [{ comp: AdminSharing }],
  'admin-links': [{ comp: PublicLinks }],
  'admin-providers': [{ comp: AdminAuth }],
  'admin-local': [{ comp: AdminLocal }],
  'admin-email': [{ comp: AdminEmail }],
  'admin-storage': [{ comp: AdminStorage }],
  'admin-backups': [{ comp: AdminBackups }],
  'admin-github': [{ comp: AdminGithub }],
  'admin-instance': [{ comp: AdminInstance }],
}
const { context, ready } = useSettings()
const entry = computed(() => SETTINGS_ENTRIES.find((e) => e.id === route.params.section) ?? SETTINGS_ENTRIES[0]!)
const tab = computed(() => entry.value.tabs?.find((x) => x.id === route.query.tab) ?? entry.value.tabs?.[0])
const key = computed(() => tab.value?.id ?? entry.value.id)
const blocks = computed(() => (BLOCKS[key.value] ?? []).filter((b) => b.when?.(context.value) ?? true))
const { wsId, workspace } = useWorkspace()
// Ligne discrète sous le titre : à qui s'applique la page. Un réglage qui s'en écarte le dit lui-même.
const scope = computed(() => t(`settings.appliesTo.${workspace.data.value?.personal && entry.value.group === 'space' ? 'personal' : tab.value?.scope ?? entry.value.scope}`, { name: workspace.data.value?.name ?? '' }))
const allowed = computed(() => entry.value.when?.(context.value) ?? true)

const root = ref<HTMLElement | null>(null)
watch(key, () => nextTick(() => root.value && motion.stagger(root.value.querySelectorAll('.ss'), { y: 8, each: 0.05 })), { immediate: true })
useHead({ title: () => `${t(tab.value?.label ?? entry.value.label)} · ${t('nav.settings')}` })
</script>

<template>
  <div ref="root" class="settings-page">
    <header class="settings-head">
      <h1 class="settings-title">{{ t(entry.label) }}</h1>
      <p class="settings-meta">{{ scope }}</p>
    </header>
    <nav v-if="allowed && entry.tabs" class="settings-tabs" :aria-label="t(entry.label)">
      <NuxtLink
        v-for="x in entry.tabs" :key="x.id" :to="links.settings(wsId, x.id)" replace class="settings-tab" :class="{ on: x.id === key }"
        :aria-current="x.id === key ? 'page' : undefined"
      >{{ t(x.label) }}</NuxtLink>
    </nav>
    <div v-if="allowed" :key="key" class="settings-blocks">
      <AppDemoLock v-for="(b, i) in blocks" :key="i" :when="!!b.locked"><component :is="b.comp" /></AppDemoLock>
    </div>
    <UiEmpty v-else-if="ready" :icon="ShieldAlert" :title="t('errors.forbidden')" />
  </div>
</template>

<style scoped>
.settings-page { max-width: 880px; margin: 0 auto; padding: 36px 40px 96px; }
.settings-head { margin: 0 0 28px; }
.settings-title { margin: 0; font-family: var(--font-display); font-size: 28px; font-weight: 600; letter-spacing: -0.02em; line-height: 1.15; color: var(--text); text-wrap: balance; }
.settings-meta { margin: 6px 0 0; color: var(--text-2); font-size: var(--fs-md); }
/* Blocs empilés : le même écart qu'entre deux sections d'un même bloc. */
.settings-blocks :deep(.ss) { margin-top: 0; }
.settings-blocks > :deep(* + .ss), .settings-blocks > :deep(* + * > .ss:first-child), .settings-blocks :deep(.ss ~ .ss) { margin-top: 20px; }
.settings-tabs { display: flex; gap: 4px; margin: 0 0 20px; border-bottom: 1px solid var(--border); overflow-x: auto; scrollbar-width: none; }
.settings-tab { flex: none; padding: 8px 10px; margin-bottom: -1px; border-bottom: 2px solid transparent; color: var(--text-2); font-size: var(--fs-md); font-weight: 500; }
.settings-tab:hover { color: var(--text); }
.settings-tab.on { color: var(--text); border-bottom-color: var(--accent); }
.settings-tab:focus-visible { outline: 2px solid var(--border-focus); outline-offset: -2px; border-radius: var(--r-xs); }
@media (pointer: coarse) { .settings-tab { padding: 12px; } }
@media (max-width: 639px) {
  .settings-page { padding: 22px 14px 64px; }
  .settings-head { margin-bottom: 20px; }
  .settings-title { font-size: 22px; }
}
</style>
