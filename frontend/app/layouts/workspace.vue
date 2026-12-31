<script setup lang="ts">
import { Home, Inbox, CircleUserRound, Search, SquarePen, Eye, X } from 'lucide-vue-next'
import { useReadingMode } from '~/composables/useReadMode'
import { isNativeApp } from '~/composables/useNative'
import gsap from 'gsap'
import { useQuery } from '@tanstack/vue-query'
import { useAccess } from '~/composables/useAccess'
import { useWorkspace, links, wsKeys } from '~/composables/useWorkspace'
import { api } from '~/composables/api'
import { workspacePreamble } from '~/editor/mathScope'
import { useWorkspaceDiagramStyles } from '~/composables/useDiagramStyles'
import { useRealtime, sendLocation, setPresenceStatus, presence, following } from '~/composables/useRealtime'
import { locationPath, locationOfRoute } from '~/composables/usePresenceInfo'
import { useIdle, useDocumentVisibility } from '@vueuse/core'
import { toast } from '~/composables/useToast'
import { useTabs, tabsEnabled, isWorkspaceLink, tabMod, draggingTab } from '~/composables/useTabs'
import { isPane } from '~/composables/usePane'
import { useAiOpenItemTracker } from '~/composables/useAiOpenItem'
import { saveScroll, restoreScroll } from '~/composables/useScrollMemory'
import { useAuth } from '~/composables/useAuth'
import { useUi, notepadOpen } from '~/composables/useUi'
import { moveRequest } from '~/composables/useMovePage'
import { studyCreateRequest } from '~/composables/useStudyCreate'
import { useShortcuts } from '~/composables/useShortcuts'
import { useUpdateCheck } from '~/composables/useUpdateCheck'
import { useReleases } from '~/composables/useReleases'
import { useLayer } from '~/composables/useLayer'
import { useNotifications } from '~/composables/useNotifications'
import { usePages } from '~/composables/usePages'
import { useBreakpoint } from '~/composables/useBreakpoint'
import { useI18n } from '~/composables/useI18n'
import { docIdOfPath } from '~/utils/shareAccess'
import { usePersonalShell, usePersonalSpace } from '~/composables/usePersonal'

const route = useRoute()
useAiOpenItemTracker()
// Coque : l'espace partagé reste autour d'un élément perso ouvert depuis lui.
const shell = usePersonalShell()
const personal = usePersonalSpace()
const { wsId, workspace, canWriteRole, member, isGuest } = useWorkspace(shell.id)
const { can } = useAccess(wsId)
const { toggleReading } = useReadingMode(wsId)
const canWrite = computed(() => can.value.editTasks)
const { user } = useAuth()
const { sidebarOpen, sidebarCollapsed, commandOpen, shortcutsOpen, openCreateTask, createBoardOpen, createTaskOpen, createEventOpen, createEventDefaults, importOpen } = useUi()
// Dialogues chargés à la demande : montés à la première ouverture, puis gardés (les animations de fermeture restent).
const everOpen = reactive({ command: false, notepad: false, board: false, shortcuts: false, task: false, move: false, study: false, event: false, import: false })
watch(commandOpen, (v) => { if (v) everOpen.command = true }, { immediate: true })
watch(notepadOpen, (v) => { if (v) everOpen.notepad = true }, { immediate: true })
watch(createBoardOpen, (v) => { if (v) everOpen.board = true }, { immediate: true })
watch(shortcutsOpen, (v) => { if (v) everOpen.shortcuts = true }, { immediate: true })
watch(createTaskOpen, (v) => { if (v) everOpen.task = true }, { immediate: true })
watch(createEventOpen, (v) => { if (v) everOpen.event = true }, { immediate: true })
watch(importOpen, (v) => { if (v) everOpen.import = true }, { immediate: true })
watch(moveRequest, (v) => { if (v) everOpen.move = true }, { immediate: true })
watch(studyCreateRequest, (v) => { if (v) everOpen.study = true }, { immediate: true })
// Échap pendant le chargement d'un de ces dialogues : son calque n'existe pas encore, celui-ci referme à sa place.
// Une fois le dialogue monté, son propre calque passe au-dessus et prend Échap comme d'habitude.
const whileLoading = (open: () => boolean, close: () => void) => useLayer(computed(open), close, { modal: true })
whileLoading(() => commandOpen.value, () => { commandOpen.value = false })
whileLoading(() => createBoardOpen.value, () => { createBoardOpen.value = false })
whileLoading(() => shortcutsOpen.value, () => { shortcutsOpen.value = false })
whileLoading(() => createTaskOpen.value, () => { createTaskOpen.value = false })
whileLoading(() => createEventOpen.value, () => { createEventOpen.value = false })
whileLoading(() => importOpen.value, () => { importOpen.value = false })
whileLoading(() => !!moveRequest.value, () => { moveRequest.value = null })
whileLoading(() => !!studyCreateRequest.value, () => { studyCreateRequest.value = null })
const { unread } = useNotifications()
const { createAndOpen } = usePages()
const { isTablet } = useBreakpoint()
const { t } = useI18n()

// Super-administrateur, et personne n'a encore choisi : prévenir des nouvelles versions ? Après les nouveautés, jamais par-dessus.
const updateCheck = useUpdateCheck()
const { unseen: unseenNotes, data: releasesInfo } = useReleases()
const askUpdates = ref(false)
watch(() => !isPane && !!updateCheck.data.value?.ask && !!releasesInfo.value && !unseenNotes.value.length, (v) => { if (v) askUpdates.value = true }, { immediate: true })

// Temps réel réservé aux membres : un invité ne reçoit pas les événements de l'espace.
// Invités aussi : ils reçoivent seulement la présence (le serveur filtre le reste).
useRealtime(computed(() => (workspace.data.value ? wsId.value : '')), computed(() => user.value?.id))

// Fuseau horaire du compte (heures des e-mails) : celui de l'appareil tant qu'aucun n'est choisi.
watch(() => user.value, (u) => {
  if (!u || u.timezone) return
  const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone
  if (timezone) api('/api/user/preferences', { method: 'PUT', body: { timezone }, silent: true }).catch(() => {})
}, { immediate: true })

// Préambule LaTeX de l'espace : appliqué à toutes les formules des pages.
// Celui de l'espace du contenu (perso compris).
const latex = useQuery({ queryKey: computed(() => wsKeys.latex(shell.routeWs.value)), queryFn: () => api<{ preamble: string }>(`/api/workspaces/${shell.routeWs.value}/latex`, { silent: true }), enabled: computed(() => !!shell.routeWs.value) })
watch(() => latex.data.value?.preamble, (p) => { workspacePreamble.value = p ?? '' }, { immediate: true })
onBeforeUnmount(() => { workspacePreamble.value = '' })
// Styles de diagramme de l'espace du contenu.
useWorkspaceDiagramStyles(shell.routeWs)

// Workspace inaccessible (supprimé, exclu...) -> retour à l'accueil global
watch(() => workspace.error.value, (e: any) => {
  if (!e || !(e.status === 404 || e.statusCode === 404 || e.status === 403)) return
  // Espace gardé autour d'un élément perso devenu inaccessible : l'espace perso reprend sa coque.
  if (shell.borrowing.value) shell.dropShell()
  else {
    // Lien d'une page sans droit : la page « demander l'accès » plutôt qu'un retour muet à l'accueil.
    const doc = docIdOfPath(route.path)
    navigateTo(doc ? `/request-access/${doc}` : '/')
  }
})

// Mémorise le dernier workspace visité
watch(wsId, (id) => { if (id) localStorage.setItem('looty.lastWorkspace', id) }, { immediate: true })

// Position de l'utilisateur pour la présence : page, tableau, tâche ouverte, ou écran.
// Un élément perso n'est jamais montré aux membres de l'espace autour.
watch(() => [route.path, route.query.task, shell.borrowing.value], () => sendLocation(shell.borrowing.value ? 'hidden' : locationOfRoute(route)), { immediate: true })

// Inactif : onglet en arrière-plan depuis une minute, ou aucune interaction depuis 5 minutes.
const { idle } = useIdle(5 * 60_000)
const visibility = useDocumentVisibility()
let hiddenTimer: ReturnType<typeof setTimeout> | null = null
watch([idle, visibility], ([i, v]) => {
  if (hiddenTimer) clearTimeout(hiddenTimer)
  if (v === 'hidden') hiddenTimer = setTimeout(() => setPresenceStatus('idle'), 60_000)
  else setPresenceStatus(i ? 'idle' : 'active')
})

// Suivi d'un membre : mon écran suit le sien ; je reprends la main en naviguant moi-même.
const router = useRouter()
const followed = computed(() => (following.value ? member(following.value) : null))
// Déconnexion brève (rechargement de page) : 10 s de grâce avant d'arrêter le suivi.
let offlineTimer: ReturnType<typeof setTimeout> | null = null
watch(() => following.value && presence.value[following.value]?.location, (loc) => {
  if (offlineTimer) { clearTimeout(offlineTimer); offlineTimer = null }
  if (!following.value) return
  if (!presence.value[following.value]) {
    const who = following.value
    offlineTimer = setTimeout(() => {
      if (following.value === who && !presence.value[who]) {
        toast(t('presence.followEnded', { name: followed.value?.name ?? '' }))
        following.value = null
      }
    }, 10_000)
    return
  }
  const path = locationPath(wsId.value, loc || undefined)
  if (!path || locationOfRoute(route) === loc) return
  navigateTo(path)
}, { immediate: true })
// Je navigue ailleurs que là où est la personne suivie : le suivi s'arrête (les
// redirections, ex. /task/x → tableau, gardent le même emplacement).
router.afterEach((to) => {
  if (!following.value) return
  const theirs = presence.value[following.value]?.location
  if (theirs && locationOfRoute(to) !== theirs) following.value = null
})
watch(wsId, () => (following.value = null))

// Personnes qui me suivent : affichées tant que dure le suivi, annoncées quand il commence.
const followers = computed(() => Object.values(presence.value)
  .filter((p) => p.following && p.following === user.value?.id && p.user_id !== user.value?.id)
  .map((p) => member(p.user_id))
  .filter((m): m is NonNullable<typeof m> => !!m))
const followersLabel = computed(() => {
  const f = followers.value
  if (f.length === 1) return t('presence.followedByOne', { name: f[0]!.name })
  if (f.length === 2) return t('presence.followedByTwo', { a: f[0]!.name, b: f[1]!.name })
  return f.length ? t('presence.followedByMany', { name: f[0]!.name, count: f.length - 1 }) : ''
})
watch(() => followers.value.map((m) => m.user_id), (now, before) => {
  if (isPane) return
  for (const id of now) if (before && !before.includes(id)) toast(t('presence.startedFollowing', { name: member(id)?.name ?? '' }))
})

// Onglets : la navigation met à jour l'onglet actif ; Ctrl/⌘+clic ou clic du milieu sur
// un lien de l'espace l'ouvre dans un nouvel onglet (Maj+Ctrl+clic : onglet du navigateur).
const tabs = useTabs(wsId)
/**
 * Raccourcis d'onglets : Alt+… partout ; dans l'application de bureau, aussi ceux d'un
 * navigateur (Ctrl+T, Ctrl+W, Ctrl+Tab, Ctrl+Maj+T, Ctrl+1…9).
 */
function tabShortcuts() {
  const when = (fn: () => unknown) => () => { if (!showTabs.value) return false; fn() }
  const list = (m: string) => [
    { keys: `${m}+t`, global: true, handler: when(() => tabs.open(links.home(wsId.value), { duplicate: true })) },
    { keys: `${m}+w`, global: true, handler: when(() => tabs.activeId.value && tabs.close(tabs.activeId.value, links.home(wsId.value))) },
    { keys: `${m}+shift+t`, global: true, handler: when(() => tabs.reopen()) },
    { keys: `${m}+pagedown`, global: true, handler: when(() => tabs.cycle(1)) },
    { keys: `${m}+pageup`, global: true, handler: when(() => tabs.cycle(-1)) },
    ...Array.from({ length: 9 }, (_, i) => ({ keys: `${m}+${i + 1}`, global: true, handler: when(() => tabs.nth(i + 1)) })),
  ]
  return [
    ...list('alt'),
    ...(tabMod === 'mod' ? [...list('mod'), { keys: 'mod+tab', global: true, handler: when(() => tabs.cycle(1)) }, { keys: 'mod+shift+tab', global: true, handler: when(() => tabs.cycle(-1)) }] : []),
  ]
}
const showTabs = computed(() => !isPane && tabsEnabled.value && !isTablet.value)
// Le volet secondaire (écran partagé) ne touche pas aux onglets : la fenêtre principale les gère.
watch(() => route.fullPath, (p) => { if (!isPane && (route.path.startsWith(`/w/${wsId.value}`) || shell.borrowing.value)) tabs.onNavigate(p) }, { immediate: true })

// --- Écran partagé : l'onglet actif à gauche, un autre onglet à droite (copie intégrée) ---
const sideTab = computed(() => (showTabs.value ? tabs.splitTab.value : null))
// Volet de droite qui a la main : un lien de la barre latérale ou de la palette s'y ouvre (pas à gauche).
const stopDivert = router.beforeEach((to, from) => {
  if (!sideTab.value || to.path === from.path) return
  const base = `/w/${wsId.value}`
  if (!to.path.startsWith(base) || !from.path.startsWith(base) || to.path.startsWith(`${base}/settings`)) return
  if (tabs.divertToSide(to.fullPath)) return false
})
onBeforeUnmount(stopDivert)
const panesEl = ref<HTMLElement | null>(null)
const resizing = ref(false)
function startResize(e: PointerEvent) {
  const el = panesEl.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  const handle = e.currentTarget as HTMLElement
  handle.setPointerCapture(e.pointerId)
  resizing.value = true
  const move = (ev: PointerEvent) => tabs.setRatio((ev.clientX - rect.left) / rect.width)
  const up = () => {
    resizing.value = false
    handle.removeEventListener('pointermove', move)
    handle.removeEventListener('pointerup', up)
    handle.removeEventListener('pointercancel', up)
  }
  handle.addEventListener('pointermove', move)
  handle.addEventListener('pointerup', up)
  handle.addEventListener('pointercancel', up)
}
function onResizerKey(e: KeyboardEvent) {
  if (e.key === 'ArrowLeft') tabs.setRatio(tabs.ratio.value - 0.03)
  else if (e.key === 'ArrowRight') tabs.setRatio(tabs.ratio.value + 0.03)
  else if (e.key === 'Home' || e.key === 'End') tabs.setRatio(0.5)
  else return
  e.preventDefault()
}
function onDropSide() {
  const id = draggingTab.value
  draggingTab.value = null
  if (id) tabs.openSide(id)
}
router.beforeEach((_to, from) => { saveScroll(from.path) })
router.afterEach((to, from) => { if (to.path !== from.path) setTimeout(() => restoreScroll(to.path), 0) })
function linkFrom(e: MouseEvent): string | null {
  const a = (e.target as HTMLElement | null)?.closest?.('a[href]') as HTMLAnchorElement | null
  if (!a || a.target === '_blank') return null
  const href = a.getAttribute('href')
  return isWorkspaceLink(href, wsId.value) || (!!personal.id.value && isWorkspaceLink(href, personal.id.value)) ? href : null
}
function onLinkClick(e: MouseEvent) {
  if (!showTabs.value || e.shiftKey || !(e.ctrlKey || e.metaKey) || e.button !== 0) return
  const href = linkFrom(e)
  if (!href) return
  e.preventDefault()
  e.stopPropagation()
  tabs.open(href, { background: true })
  toast(t('tabs.opened'), { duration: 2000 })
}
function onAuxClick(e: MouseEvent) {
  if (!showTabs.value || e.button !== 1) return
  const href = linkFrom(e)
  if (!href) return
  e.preventDefault()
  e.stopPropagation()
  tabs.open(href, { background: true })
}
function onMiddleDown(e: MouseEvent) {
  // Pas de défilement automatique sur un lien ouvert en onglet.
  if (showTabs.value && e.button === 1 && linkFrom(e)) e.preventDefault()
}
onMounted(() => {
  document.addEventListener('click', onLinkClick, true)
  document.addEventListener('auxclick', onAuxClick, true)
  document.addEventListener('mousedown', onMiddleDown, true)
})
onBeforeUnmount(() => {
  document.removeEventListener('click', onLinkClick, true)
  document.removeEventListener('auxclick', onAuxClick, true)
  document.removeEventListener('mousedown', onMiddleDown, true)
})

useShortcuts([
  { keys: 'mod+k', global: true, handler: () => (commandOpen.value = !commandOpen.value) },
  { keys: 'mod+alt+n', global: true, handler: () => { notepadOpen.value = !notepadOpen.value } },
  { keys: '/', handler: () => (commandOpen.value = true) },
  { keys: '?', handler: () => (shortcutsOpen.value = true) },
  ...tabShortcuts(),
  { keys: 'mod+shift+e', global: true, handler: () => toggleReading() },
  { keys: '[', handler: () => (sidebarCollapsed.value = !sidebarCollapsed.value) },
  { keys: 'c', handler: () => canWrite.value && openCreateTask() },
  { keys: 'g h', handler: () => navigateTo(links.home(wsId.value)) },
  { keys: 'g i', handler: () => navigateTo(links.inbox(wsId.value)) },
  { keys: 'g m', handler: () => navigateTo(links.myTasks(wsId.value)) },
  { keys: 'g d', handler: () => navigateTo(links.docs(wsId.value)) },
  { keys: 'g s', handler: () => navigateTo(links.settings(wsId.value)) },
])

// --- Tiroir mobile : ouverture animée + glisser pour fermer ---
const drawer = ref<HTMLElement | null>(null)
watch(sidebarOpen, (v) => {
  if (!drawer.value || !isTablet.value) return
  gsap.to(drawer.value, { x: v ? 0 : '-100%', duration: v ? 0.32 : 0.22, ease: v ? 'expo.out' : 'power2.in' })
})
watch(isTablet, (m) => {
  if (drawer.value) gsap.set(drawer.value, { x: m && !sidebarOpen.value ? '-100%' : 0 })
})
onMounted(() => { if (drawer.value && isTablet.value) gsap.set(drawer.value, { x: '-100%' }) })

let startX = 0
let dx = 0
function onTouchStart(e: TouchEvent) { startX = e.touches[0]?.clientX ?? 0; dx = 0 }
function onTouchMove(e: TouchEvent) {
  dx = Math.min(0, (e.touches[0]?.clientX ?? startX) - startX)
  if (drawer.value) gsap.set(drawer.value, { x: dx })
}
function onTouchEnd() {
  if (dx < -70) sidebarOpen.value = false
  else if (drawer.value) gsap.to(drawer.value, { x: 0, duration: 0.2, ease: 'power2.out' })
}

// Ouverture par glissement depuis le bord gauche
function onEdgeStart(e: TouchEvent) {
  if (isNativeApp) return
  if (!isTablet.value || sidebarOpen.value) return
  if ((e.touches[0]?.clientX ?? 99) < 18) sidebarOpen.value = true
}
</script>

<template>
  <div class="app" :class="{ collapsed: sidebarCollapsed && !isTablet, pane: isPane }" @touchstart.passive="onEdgeStart">
    <Transition name="fade">
      <div v-if="sidebarOpen && isTablet && !isPane" class="drawer-overlay" @click="sidebarOpen = false" />
    </Transition>
    <aside
      v-if="!isPane"
      ref="drawer"
      class="app-sidebar"
      @touchstart.passive="isTablet && onTouchStart($event)"
      @touchmove.passive="isTablet && onTouchMove($event)"
      @touchend="isTablet && onTouchEnd()"
    >
      <AppShellScope :ws="wsId"><AppSidebar /></AppShellScope>
    </aside>

    <main class="app-main" :class="{ following: !!followed }">
      <AppShellScope v-if="showTabs" :ws="wsId"><AppTabBar /></AppShellScope>
      <AppUpdateBanner />
      <AppOfflineBanner />
      <AppAndroidBanner />
      <div ref="panesEl" class="panes" :class="{ split: !!sideTab, resizing }">
        <div class="pane-main" :class="{ focused: !!sideTab && !tabs.focusSide.value }" :style="sideTab ? { flex: `0 0 calc(${tabs.ratio.value * 100}% - 3px)` } : undefined" @pointerdown.capture="sideTab && tabs.setFocus('main')">
          <slot />
        </div>
        <template v-if="sideTab">
          <div
            class="pane-resizer" role="separator" aria-orientation="vertical" tabindex="0" :aria-label="t('tabs.resize')" :aria-valuenow="Math.round(tabs.ratio.value * 100)"
            @pointerdown.prevent="startResize" @keydown="onResizerKey" @dblclick="tabs.setRatio(0.5)"
          />
          <AppSplitPane :tab="sideTab" :focused="tabs.focusSide.value" />
        </template>
        <div v-if="draggingTab && showTabs" class="drop-side" @dragover.prevent @drop.prevent="onDropSide"><span>{{ t('tabs.dropSide') }}</span></div>
      </div>
      <Transition name="rm">
        <div v-if="followed" class="follow-badge">
          <UiAvatar :name="followed.name" :src="followed.avatar_url" :size="18" />
          <Eye :size="13" /> {{ t('presence.followingName', { name: followed.name }) }}
          <button class="follow-stop" :aria-label="t('presence.stopFollowing')" @click="following = null"><X :size="13" /></button>
        </div>
      </Transition>
      <Transition name="rm">
        <div v-if="followers.length && !isPane" class="followers-badge" :class="{ below: !!followed }" role="status">
          <span class="fb-avatars"><UiAvatar v-for="m in followers.slice(0, 3)" :key="m.user_id" :name="m.name" :src="m.avatar_url" :size="18" /></span>
          <Eye :size="13" /> {{ followersLabel }}
        </div>
      </Transition>
    </main>

    <!-- Barre d'onglets mobile -->
    <nav v-if="!isPane" class="tabbar" :aria-label="t('nav.main')">
      <NuxtLink :to="links.home(wsId)" class="tab" :class="{ active: route.path === links.home(wsId) }"><Home :size="20" /><span>{{ t('nav.home') }}</span></NuxtLink>
      <NuxtLink :to="links.inbox(wsId)" class="tab" active-class="active">
        <span class="tab-icon"><Inbox :size="20" /><span v-if="unread" class="tab-badge">{{ unread > 9 ? '9+' : unread }}</span></span>
        <span>{{ t('nav.inbox') }}</span>
      </NuxtLink>
      <button v-if="canWrite" class="tab tab-primary" :aria-label="t('task.new')" @click="openCreateTask()"><SquarePen :size="20" /></button>
      <NuxtLink :to="links.myTasks(wsId)" class="tab" active-class="active"><CircleUserRound :size="20" /><span>{{ t('nav.myTasksShort') }}</span></NuxtLink>
      <button class="tab" @click="commandOpen = true"><Search :size="20" /><span>{{ t('nav.search') }}</span></button>
    </nav>

    <AppShellScope :ws="wsId">
      <LazyAppCommandPalette v-if="everOpen.command" />
      <LazyAppNotepad v-if="!isPane && everOpen.notepad" />
      <AppWorkOnDialog v-if="!isPane" />
      <LazyAppCreateBoardDialog v-if="everOpen.board" />
      <LazyCalendarEventDialog v-if="everOpen.event" v-model:open="createEventOpen" :defaults="createEventDefaults" />
      <LazyDocImportDialog v-if="everOpen.import" v-model:open="importOpen" />
    </AppShellScope>
    <AppWhatsNewDialog v-if="!isPane" />
    <LazyAppUpdateCheckDialog v-if="askUpdates" />
    <LazyAppShortcutsDialog v-if="everOpen.shortcuts" />
    <LazyTaskCreateDialog v-if="everOpen.task" />
    <LazyDocMoveDialog v-if="!isPane && everOpen.move" />
    <LazyStudyCreateDialog v-if="!isPane && everOpen.study" />
  </div>
</template>

<style scoped>
/* Application Android native : sa propre navigation remplace celle du site. */
:global(html.native-embed .tabbar) { display: none !important; }
:global(html.native-embed .app-main) { padding-bottom: 0 !important; }
.app-main.following { box-shadow: inset 0 0 0 2px var(--accent); }
.follow-badge {
  position: fixed; left: 50%; top: 10px; transform: translateX(-50%); z-index: 61;
  display: inline-flex; align-items: center; gap: 7px; padding: 4px 6px 4px 6px; border-radius: var(--r-full);
  background: var(--accent); color: var(--text-on-accent); font-size: var(--fs-sm); font-weight: 500; box-shadow: var(--shadow-lg);
}
.followers-badge {
  position: fixed; left: 50%; top: 10px; transform: translateX(-50%); z-index: 61;
  display: inline-flex; align-items: center; gap: 7px; padding: 4px 12px 4px 6px; border-radius: var(--r-full);
  background: var(--bg-elevated); color: var(--text-2); font-size: var(--fs-sm); font-weight: 500;
  box-shadow: var(--shadow-lg), 0 0 0 1px var(--accent);
}
.followers-badge.below { top: 44px; }
.fb-avatars { display: inline-flex; }
.fb-avatars > * + * { margin-left: -6px; }
.follow-stop { width: 20px; height: 20px; display: grid; place-items: center; border-radius: 50%; color: var(--text-on-accent); }
.follow-stop:hover { background: color-mix(in srgb, var(--text-on-accent) 20%, transparent); }
.rm-enter-active, .rm-leave-active { transition: opacity var(--dur-fast), transform var(--dur-fast); }
.rm-enter-from, .rm-leave-to { opacity: 0; transform: translate(-50%, 6px); }
.app {
  display: grid;
  grid-template-columns: var(--sidebar-w) minmax(0, 1fr);
  height: calc(100dvh - var(--demo-banner-h, 0px));
  overflow: hidden;
  transition: grid-template-columns var(--dur-slow) var(--ease-out);
}
.app.collapsed { grid-template-columns: 0 minmax(0, 1fr); }
/* Volet secondaire de l'écran partagé : la page seule, sans barre latérale. */
.app.pane { grid-template-columns: minmax(0, 1fr); }
.app.pane .app-main { padding-bottom: 0; }
.panes { position: relative; flex: 1; min-height: 0; display: flex; }
.pane-main { position: relative; flex: 1 1 0; min-width: 0; min-height: 0; display: flex; flex-direction: column; }
.pane-main::before { content: ''; position: absolute; top: 0; left: 0; right: 0; height: 2px; background: transparent; z-index: 5; pointer-events: none; transition: background var(--dur-fast); }
.pane-main.focused::before { background: var(--accent); }
.pane-resizer { flex: none; width: 6px; cursor: col-resize; background: var(--border); position: relative; z-index: 6; transition: background var(--dur-fast); touch-action: none; }
.pane-resizer:hover, .pane-resizer:focus-visible, .panes.resizing .pane-resizer { background: var(--accent); outline: none; }
.panes.resizing { user-select: none; cursor: col-resize; }
.panes.resizing :deep(iframe) { pointer-events: none; }
.drop-side {
  position: absolute; top: 0; right: 0; bottom: 0; width: 50%; z-index: 40; display: grid; place-items: center;
  background: color-mix(in srgb, var(--accent) 12%, transparent); box-shadow: inset 0 0 0 2px var(--accent); color: var(--accent-text); font-weight: 600;
}
.app-sidebar { min-width: 0; overflow: hidden; z-index: 30; }
.app-main {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg);
}
.drawer-overlay { position: fixed; inset: 0; z-index: 40; background: var(--bg-overlay); }
.tabbar { display: none; }

@media (max-width: 1023px) {
  .app { grid-template-columns: minmax(0, 1fr); }
  .app-sidebar {
    position: fixed;
    top: 0;
    left: 0;
    bottom: 0;
    width: min(86vw, 300px);
    z-index: 50;
    box-shadow: var(--shadow-lg);
  }
  .app-sidebar :deep(.sidebar) { width: 100%; }
}

@media (max-width: 639px) {
  .app-main { padding-bottom: calc(56px + var(--safe-bottom)); }
  .tabbar {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 35;
    display: flex;
    align-items: stretch;
    justify-content: space-around;
    height: calc(56px + var(--safe-bottom));
    padding-bottom: var(--safe-bottom);
    background: var(--bg-sidebar);
    border-top: 1px solid var(--border);
  }
  .tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    color: var(--text-2);
    font-size: 10.5px;
    font-weight: 500;
    transition: color var(--dur-fast) var(--ease);
  }
  .tab.active { color: var(--text); font-weight: 600; }
  .tab:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); border-radius: var(--r-md); }
  .tab-icon { position: relative; display: grid; }
  .tab-badge {
    position: absolute;
    top: -4px;
    right: -8px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: var(--r-full);
    background: var(--accent);
    color: var(--text-on-accent);
    font-size: 9.5px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .tab-primary { flex: none; width: 44px; height: 44px; margin: auto 6px; border-radius: var(--r-lg); background: var(--accent); color: var(--text-on-accent); box-shadow: var(--shadow-sm); }
  .tab-primary:active { transform: scale(0.96); }
}
</style>
