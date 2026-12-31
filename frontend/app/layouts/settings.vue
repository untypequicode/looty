<script setup lang="ts">
import type { Component } from 'vue'
import { Activity, Bell, BookOpen, Building2, ChevronLeft, DatabaseBackup, ExternalLink, HardDrive, LayoutTemplate, Menu, Plug, Search, Server, ShieldCheck, SlidersHorizontal, UserCog, UserRound, Users, Webhook, Wrench } from 'lucide-vue-next'
import { useSettings } from '~/composables/useSettings'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'
import { docsSite } from '~/utils/docsSite'
import { useShortcuts } from '~/composables/useShortcuts'

const route = useRoute()
const { wsId, workspace } = useWorkspace()
const { user } = useAuth()
const { t } = useI18n()
const navOpen = ref(false)
const personal = computed(() => !!workspace.data.value?.personal)
watch(() => route.fullPath, () => (navOpen.value = false))

const { entries, search } = useSettings()
const ICONS: Record<string, Component> = {
  profile: UserRound, preferences: SlidersHorizontal, notifications: Bell, connections: Plug, data: DatabaseBackup,
  workspace: Building2, tools: Wrench, team: Users, templates: LayoutTemplate, integrations: Webhook,
  admin: Activity, 'admin-users': UserCog, 'admin-auth': ShieldCheck, 'admin-services': HardDrive, 'admin-instance': Server,
}
const groups = computed(() => [
  { key: 'account', title: t('settings.groups.account') },
  { key: 'space', title: personal.value ? t('personal.title') : workspace.data.value?.name ?? t('settings.groups.workspace') },
  { key: 'admin', title: t('settings.groups.admin') },
].map((g) => ({ ...g, items: entries.value.filter((e) => e.group === g.key) })).filter((g) => g.items.length))

const query = ref('')
const hits = computed(() => search(query.value).slice(0, 12))
const box = ref<HTMLElement | null>(null)
function openFirst() { if (hits.value[0]) open(hits.value[0].id) }
function open(id: string) { query.value = ''; navigateTo(links.settings(wsId.value, id)) }
/** Flèches : du champ à la liste, puis d'un résultat à l'autre. */
function step(e: KeyboardEvent, d: number) {
  const all = [...(box.value?.querySelectorAll<HTMLElement>('input, .st-hit') ?? [])]
  const next = all[all.indexOf(document.activeElement as HTMLElement) + d]
  if (next) { e.preventDefault(); next.focus() }
}
// Aide : la documentation du site officiel, dans la langue de l'interface (le guide d'hébergement : administrateurs).
const docs = computed(() => {
  return [{ href: docsSite('use/'), label: t('settings.help.guide') }, ...(user.value?.is_super_admin ? [{ href: docsSite('host/'), label: t('settings.help.host') }] : [])]
})
const current = computed(() => (route.params.section as string) || 'profile')

useShortcuts([{ keys: 'escape', handler: () => { if (query.value) { query.value = ''; return }; if (document.querySelector('[role=dialog]')) return false; navigateTo(links.home(wsId.value)) } }])
</script>

<template>
  <div class="st-app">
    <Transition name="fade"><div v-if="navOpen" class="st-overlay" @click="navOpen = false" /></Transition>
    <nav class="st-nav sidebar" :class="{ open: navOpen }" :aria-label="t('nav.settings')">
      <NuxtLink :to="links.home(wsId)" class="st-back sb-item"><ChevronLeft :size="16" class="sb-icon" /> <span class="sb-label">{{ t('settings.backToApp') }}</span></NuxtLink>
      <div ref="box" class="st-find" role="search" @keydown.down="step($event, 1)" @keydown.up="step($event, -1)">
        <UiInput v-model="query" size="sm" :icon="Search" :placeholder="t('settings.search')" :aria-label="t('settings.search')" @keydown.enter="openFirst" @keydown.esc.stop="query = ''" />
        <div v-if="query.trim()" class="st-hits" aria-live="polite">
          <NuxtLink v-for="h in hits" :key="h.id" :to="links.settings(wsId, h.id)" class="st-hit" @click="query = ''">
            <span class="st-hit-label">{{ h.label }}</span>
            <span class="st-hit-place">{{ [h.place, t(`settings.scope.${h.scope}`)].filter(Boolean).join(' · ') }}</span>
          </NuxtLink>
          <p v-if="!hits.length" class="st-none">{{ t('settings.searchNone') }}</p>
        </div>
      </div>
      <template v-if="!query.trim()">
      <section v-for="g in groups" :key="g.key" class="st-group">
        <div class="st-group-title sb-section-title truncate">{{ g.title }}</div>
        <NuxtLink
          v-for="i in g.items" :key="i.id" :to="links.settings(wsId, i.id)" class="st-item sb-item" :class="{ active: current === i.id }"
          :aria-current="current === i.id ? 'page' : undefined"
        >
          <component :is="ICONS[i.id]" :size="15" class="sb-icon" /> <span class="sb-label truncate">{{ t(i.label) }}</span>
        </NuxtLink>
      </section>
      <section class="st-group">
        <div class="st-group-title sb-section-title truncate">{{ t('settings.help.title') }}</div>
        <a v-for="d in docs" :key="d.href" :href="d.href" target="_blank" rel="noopener" class="st-item sb-item">
          <BookOpen :size="15" class="sb-icon" /> <span class="sb-label truncate">{{ d.label }}</span> <ExternalLink :size="12" class="st-ext" />
        </a>
      </section>
      </template>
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
.st-find { margin-top: 8px; }
.st-find + .st-group { margin-top: 14px; }
.st-hits { display: flex; flex-direction: column; gap: 1px; margin-top: 8px; }
.st-hit { display: flex; flex-direction: column; gap: 1px; padding: 7px 9px; border-radius: var(--r-md); color: var(--text); }
.st-hit:hover { background: var(--bg-hover); }
.st-hit:focus-visible { outline: none; background: var(--bg-active); box-shadow: 0 0 0 2px var(--border-focus); }
.st-hit-label { font-size: var(--fs-md); font-weight: 500; }
.st-hit-place { color: var(--text-2); font-size: var(--fs-xs); line-height: 1.4; }
.st-none { margin: 0; padding: 8px 9px; color: var(--text-2); font-size: var(--fs-sm); }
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
