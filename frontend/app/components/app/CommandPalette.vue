<script setup lang="ts">
import type { Component } from 'vue'
import {
  Search, FileText, Kanban, Settings, Palette, Building2, Lock, ChevronLeft,
  Sun, Moon, Languages, Users, CheckSquare, CornerDownLeft, Keyboard, LogOut,
  BookOpen, BookCheck, PencilLine, Sparkles, Columns2, CalendarDays, File, Folder, FolderCode, Hash,
} from 'lucide-vue-next'
import { useTabs, tabsEnabled } from '~/composables/useTabs'
import { isPane } from '~/composables/usePane'
import { useBreakpoint } from '~/composables/useBreakpoint'
import { useReadingMode } from '~/composables/useReadMode'
import { refDebounced } from '@vueuse/core'
import { useUi } from '~/composables/useUi'
import { useWorkspace, useWorkspaces, links } from '~/composables/useWorkspace'
import { useNavDefs } from '~/composables/useNavDefs'
import { useCreateActions } from '~/composables/useCreateActions'
import { useSettings } from '~/composables/useSettings'
import { openPersonalSpace } from '~/composables/usePersonal'
import { useMemberPrefs } from '~/composables/usePrefs'
import { AVAILABLE_THEMES } from '~/utils/appearance'
import { THEME_PREVIEW } from '~/utils/themePreview'
import { useTheme } from '~/composables/useTheme'
import { useI18n } from '~/composables/useI18n'
import { useAuth } from '~/composables/useAuth'
import { api } from '~/composables/api'
import type { SearchResult } from '~/types'
import { motion } from '~/composables/useMotion'
import { fold } from '~/utils/fold'

interface Cmd {
  id: string
  group: string
  label: string
  hint?: string
  icon?: Component
  emoji?: string | null
  shortcut?: string | string[]
  keywords?: string
  /** Mot-clé de l'élément qui correspond à la recherche. */
  keyword?: string | null
  /** Page de type présentation : aperçu de sa première diapositive. */
  slidesId?: string
  /** Pastille d'un thème : fond et accent. */
  swatch?: [string, string]
  run: () => void
}

const { commandOpen, commandQuery, shortcutsOpen, pageCommands } = useUi()
const { wsId, boards, pages, isGuest } = useWorkspace()
const navDefs = useNavDefs(wsId)
const createActions = useCreateActions()
const { search: searchSettings } = useSettings()
const { data: spaces } = useWorkspaces()
const { update: updateWsPrefs } = useMemberPrefs<{ theme?: string }>(wsId)
const tabsApi = useTabs(wsId)
const { isTablet: tabletScreen } = useBreakpoint()
const { reading, toggleReading, canToggle } = useReadingMode(wsId)
const { mode, setTheme } = useTheme()
const { t, locale, setLocale } = useI18n()
const { logout } = useAuth()

const query = ref('')
/** Liste ouverte dans la palette (espaces ou thèmes) ; vide : toutes les commandes. */
const sub = ref<'' | 'spaces' | 'themes'>('')
function openSub(s: '' | 'spaces' | 'themes') {
  sub.value = s
  query.value = ''
  active.value = 0
  nextTick(() => input.value?.focus())
}
const debounced = refDebounced(query, 180)
const active = ref(0)
const remote = ref<SearchResult[]>([])
const searching = ref(false)
const input = ref<HTMLInputElement | null>(null)
const list = ref<HTMLElement | null>(null)

watch(commandOpen, (v) => {
  if (v) {
    query.value = commandQuery.value
    commandQuery.value = ''
    sub.value = ''
    remote.value = []
    active.value = 0
    nextTick(() => input.value?.focus())
  }
}, { immediate: true })

const NAV_SHORTCUT: Record<string, string[]> = { home: ['G', 'H'], inbox: ['G', 'I'], myTasks: ['G', 'M'], docs: ['G', 'D'] }
const NAV_KEYWORDS: Record<string, string> = { graph: 'graphe links liens obsidian', activity: 'activité history historique', drive: 'fichiers files', calendar: 'agenda planning', mail: 'email courriel', study: 'quiz flashcards fiches révision', projects: 'latex jupyter notebook site code' }

function go(path: string) {
  commandOpen.value = false
  navigateTo(path)
}

const staticCommands = computed<Cmd[]>(() => {
  const nav = t('command.groups.navigation')
  const act = t('command.groups.actions')
  const pref = t('command.groups.preferences')
  return [
    ...pageCommands.value.map((c) => ({ ...c, run: () => { commandOpen.value = false; c.run() } })),
    ...createActions.value.map((a) => ({ id: `new-${a.id}`, group: act, label: a.label, icon: a.icon, shortcut: a.shortcut, keywords: a.keywords, run: () => { commandOpen.value = false; a.run() } })),
    ...Object.entries(navDefs).filter(([, d]) => d.when?.() ?? true).map(([k, d]) => ({ id: k, group: nav, label: d.label(), icon: d.icon, shortcut: NAV_SHORTCUT[k], keywords: NAV_KEYWORDS[k], run: () => go(d.to()) })),
    { id: 'settings', group: nav, label: t('nav.settings'), icon: Settings, shortcut: ['G', 'S'], run: () => go(links.settings(wsId.value)) },
    { id: 'members', group: nav, label: t('settings.nav.members'), icon: Users, run: () => go(links.settings(wsId.value, 'members')) },
    ...((spaces.value?.length ?? 0) > 1 ? [{ id: 'spaces', group: nav, label: t('shell.switchSpace'), icon: Building2, keywords: 'workspace espace switch changer', run: () => openSub('spaces') }] : []),
    ...(!isPane && tabsEnabled.value && !tabletScreen.value ? [{ id: 'split', group: act, label: tabsApi.splitTab.value ? t('tabs.closeSplit') : t('tabs.split'), icon: Columns2, keywords: 'split côte à côte partage écran tabs onglets', run: () => { commandOpen.value = false; if (tabsApi.splitTab.value) tabsApi.closeSplit(); else tabsApi.openSide(tabsApi.activeId.value) } }] : []),
    { id: 'theme', group: pref, label: mode.value === 'light' ? t('command.darkTheme') : t('command.lightTheme'), icon: mode.value === 'light' ? Moon : Sun, run: () => { setTheme(mode.value === 'light' ? 'dark' : 'light'); commandOpen.value = false } },
    ...(isGuest.value ? [] : [{ id: 'themes', group: pref, label: t('shell.switchTheme'), icon: Palette, keywords: 'theme look apparence appearance couleurs', run: () => openSub('themes') }]),
    { id: 'lang', group: pref, label: locale.value === 'fr' ? 'Switch to English' : 'Passer en français', icon: Languages, keywords: 'language langue', run: () => { setLocale(locale.value === 'fr' ? 'en' : 'fr'); commandOpen.value = false } },
    ...(canToggle.value ? [{ id: 'readmode', group: pref, label: reading.value ? t('readMode.toEdit') : t('readMode.toRead'), icon: reading.value ? PencilLine : BookOpen, shortcut: ['mod', 'shift', 'E'], keywords: 'read only lecture seule edit', run: () => { toggleReading(); commandOpen.value = false } }] : []),
    { id: 'whats-new', group: pref, label: t('releases.whatsNew'), icon: Sparkles, keywords: 'nouveautés release notes version mise à jour update', run: () => go(`/w/${wsId.value}/whats-new`) },
    { id: 'shortcuts', group: pref, label: t('nav.shortcuts'), icon: Keyboard, shortcut: '?', run: () => { commandOpen.value = false; shortcutsOpen.value = true } },
    { id: 'logout', group: pref, label: t('auth.logout'), icon: LogOut, run: logout },
  ]
})

const spaceCommands = computed<Cmd[]>(() => (spaces.value ?? []).filter((w) => w.id !== wsId.value).map((w) => ({
  id: `w-${w.id}`, group: t('shell.spaces'), label: w.personal ? t('personal.title') : w.name, icon: w.personal ? Lock : Building2,
  run: () => { commandOpen.value = false; if (w.personal) openPersonalSpace(w.id); else navigateTo(links.home(w.id)) },
})))
const themeCommands = computed<Cmd[]>(() => AVAILABLE_THEMES.map((id) => {
  const c = THEME_PREVIEW[id][document.documentElement.classList.contains('light') ? 'light' : 'dark']
  return { id: `t-${id}`, group: t('shell.themes'), label: t(`appearance.themes.${id}`), swatch: [c[0], c[4]], run: () => { updateWsPrefs({ theme: id }); commandOpen.value = false } }
}))

const entityCommands = computed<Cmd[]>(() => [
  ...spaceCommands.value,
  ...(boards.data.value ?? []).map((b) => ({
    id: `b-${b.id}`, group: t('nav.boards'), label: b.name, icon: Kanban, run: () => go(links.board(wsId.value, b.id)),
  })),
  ...(pages.data.value ?? []).map((p) => ({
    id: `p-${p.id}`, group: t('nav.docs'), label: p.title || t('docs.untitled'), icon: FileText, emoji: p.icon, slidesId: p.default_view === 'slides' ? p.id : undefined, run: () => go(links.doc(wsId.value, p.id)),
  })),
])

/** Derniers documents ouverts, proposés avant toute saisie. */
const recentCommands = computed<Cmd[]>(() => {
  const byId = new Map(entityCommands.value.map((c) => [c.id, c]))
  return (pages.data.value ?? []).filter((p) => p.last_viewed_at)
    .sort((a, b) => b.last_viewed_at!.localeCompare(a.last_viewed_at!)).slice(0, 5)
    .flatMap((p) => { const c = byId.get(`p-${p.id}`); return c ? [{ ...c, group: t('shell.recent') }] : [] })
})

/** Correspondance floue simple, sans casse ni accents : toutes les lettres dans l'ordre. */
function score(text: string, q: string): number {
  const s = fold(text)
  if (s.startsWith(q)) return 3
  if (s.includes(q)) return 2
  let i = 0
  for (const ch of s) if (ch === q[i]) i++
  return i === q.length ? 1 : 0
}

const results = computed<Cmd[]>(() => {
  const raw = query.value.trim()
  const q = fold(raw)
  // « #mot-clé » : seulement les éléments qui portent ce mot-clé (recherche du serveur).
  const kwOnly = raw.startsWith('#')
  if (sub.value) return (sub.value === 'spaces' ? spaceCommands.value : themeCommands.value).filter((c) => !q || score(c.label, q) > 0)
  if (!q) return [...recentCommands.value, ...staticCommands.value]
  const local = kwOnly ? [] : [...staticCommands.value, ...entityCommands.value]
    .map((c) => ({ c, s: score(`${c.label} ${c.keywords ?? ''}`, q) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s)
    .slice(0, 14)
    .map((x) => x.c)
  const settings: Cmd[] = kwOnly || q.length < 3 ? [] : searchSettings(raw).slice(0, 6).map((h) => ({
    id: `set-${h.id}`, group: t('nav.settings'), label: h.label, hint: h.place || undefined, icon: Settings, run: () => go(links.settings(wsId.value, h.id)),
  }))
  const seen = new Set(local.map((c) => c.id))
  const rem: Cmd[] = remote.value
    .filter((r) => !seen.has(`p-${r.id}`) && !seen.has(`b-${r.id}`))
    .map((r) => ({
      id: `r-${r.id}`,
      group: t(`command.groups.${GROUP[r.type]}`),
      label: r.title || t('docs.untitled'),
      hint: (r.date ? eventDate(r.date) + (r.snippet ? ` · ${r.snippet}` : '') : r.snippet)?.replace(/\s+/g, ' ').trim().slice(0, 80) || undefined,
      icon: ICON[r.type],
      emoji: r.icon,
      keyword: r.keyword,
      slidesId: r.type === 'page' && pages.data.value?.find((p) => p.id === r.id)?.default_view === 'slides' ? r.id : undefined,
      run: () => go(resultLink(r)),
    }))
  return [...local, ...settings, ...rem]
})

const GROUP: Record<SearchResult['type'], string> = { page: 'content', study: 'content', board: 'boards', project: 'projects', task: 'tasks', event: 'events', calendar_event: 'events', file: 'files', folder: 'files' }
const ICON: Record<SearchResult['type'], Component> = { page: FileText, study: BookCheck, board: Kanban, project: FolderCode, task: CheckSquare, event: CalendarDays, calendar_event: CalendarDays, file: File, folder: Folder }
const eventDate = (d: string) => new Date(d).toLocaleDateString(locale.value, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' })

function resultLink(r: SearchResult): string {
  const ws = wsId.value
  switch (r.type) {
    case 'study': return links.studySet(ws, r.id)
    case 'task': return links.task(ws, r.parent_id!, r.id)
    case 'board': return links.board(ws, r.id)
    case 'project': return r.parent_id ? links.doc(ws, r.parent_id) : `/w/${ws}/projects/${r.id}`
    case 'event': return `${links.calendar(ws)}?event=${r.id}`
    case 'calendar_event': return `${links.calendar(ws)}?date=${encodeURIComponent(r.date ?? '')}`
    case 'file': return `/w/${ws}/drive${r.folder ? `?folder=${encodeURIComponent(r.folder)}` : ''}`
    case 'folder': {
      const path = r.folder ? `${r.folder}/${r.title}` : r.title
      return `/w/${ws}/drive?folder=${encodeURIComponent(path)}`
    }
    default: return links.doc(ws, r.id)
  }
}

const grouped = computed(() => {
  const out: { group: string; items: (Cmd & { index: number })[] }[] = []
  results.value.forEach((c, index) => {
    let g = out.find((x) => x.group === c.group)
    if (!g) out.push((g = { group: c.group, items: [] }))
    g.items.push({ ...c, index })
  })
  return out
})

watch(debounced, async (q) => {
  if (sub.value || q.trim().length < 2 || !wsId.value) { remote.value = []; return }
  searching.value = true
  try {
    const r = await api<{ results: SearchResult[] }>(`/api/workspaces/${wsId.value}/search?q=${encodeURIComponent(q.trim())}`, { silent: true })
    if (q === debounced.value) remote.value = r.results
  } catch { remote.value = [] } finally { searching.value = false }
})
watch(query, () => (active.value = 0))

function onKey(e: KeyboardEvent) {
  const n = results.value.length
  if (e.key === 'ArrowDown') { e.preventDefault(); active.value = (active.value + 1) % Math.max(1, n); scrollActive() }
  else if (e.key === 'ArrowUp') { e.preventDefault(); active.value = (active.value - 1 + n) % Math.max(1, n); scrollActive() }
  else if (e.key === 'Enter') { e.preventDefault(); results.value[active.value]?.run() }
  else if (e.key === 'Backspace' && sub.value && !query.value) { e.preventDefault(); openSub('') }
}
function scrollActive() {
  nextTick(() => list.value?.querySelector('.cmd-item.active')?.scrollIntoView({ block: 'nearest' }))
}

watch(grouped, () => nextTick(() => {
  if (list.value) motion.stagger(list.value.querySelectorAll('.cmd-item'), { y: 3, each: 0.008 })
}))
</script>

<template>
  <UiDialog v-model:open="commandOpen" :width="620" headless top>
    <div class="cmd">
      <div class="cmd-search">
        <button v-if="sub" class="cmd-back" :aria-label="t('shell.backToAll')" @click="openSub('')"><ChevronLeft :size="16" /></button>
        <Search v-else :size="16" class="faint" />
        <input ref="input" v-model="query" :placeholder="sub === 'spaces' ? t('shell.pickSpace') : sub === 'themes' ? t('shell.pickTheme') : t('command.placeholder')" @keydown="onKey" />
        <UiSpinner v-if="searching" :size="14" />
        <UiKbd v-else keys="esc" />
      </div>
      <div ref="list" class="cmd-list">
        <div v-for="g in grouped" :key="g.group" class="cmd-group">
          <div class="cmd-group-title">{{ g.group }}</div>
          <button
            v-for="c in g.items"
            :key="c.id"
            class="cmd-item"
            :class="{ active: active === c.index }"
            @mousemove="active = c.index"
            @click="c.run()"
          >
            <SlidesPreview v-if="c.slidesId" :ws-id="wsId" :page-id="c.slidesId" :margin="80" class="cmd-thumb" />
            <span v-else-if="c.swatch" class="cmd-swatch" :style="{ background: c.swatch[0] }"><i :style="{ background: c.swatch[1] }" /></span>
            <span v-else-if="c.emoji" class="cmd-emoji">{{ c.emoji }}</span>
            <component :is="c.icon" v-else :size="16" class="cmd-icon" />
            <span class="cmd-label truncate">{{ c.label }}</span>
            <span v-if="c.keyword" class="cmd-kw"><Hash :size="11" />{{ c.keyword }}</span>
            <span v-if="c.hint" class="cmd-hint truncate">{{ c.hint }}</span>
            <UiKbd v-if="c.shortcut" :keys="c.shortcut" />
            <CornerDownLeft v-else-if="active === c.index" :size="13" class="faint" />
          </button>
        </div>
        <div v-if="!results.length && !searching" class="cmd-empty">{{ t('common.noResults') }}</div>
      </div>
    </div>
  </UiDialog>
</template>

<style scoped>
.cmd { margin: -12px -20px -20px; }
.cmd-search {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 54px;
  padding: 0 16px;
  border-bottom: 1px solid var(--border);
}
.cmd-search input {
  flex: 1;
  border: none;
  outline: none;
  background: transparent;
  font-family: var(--font);
  font-size: var(--fs-lg, 15px);
  color: var(--text);
}
.cmd-search input::placeholder { color: var(--text-3); }
.cmd-list { max-height: min(420px, 60vh); overflow-y: auto; padding: 6px; }
.cmd-group + .cmd-group { margin-top: 6px; }
.cmd-group-title { font-size: var(--fs-xs); color: var(--text-2); padding: 8px 10px 4px; font-weight: 600; }
.cmd-item {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  height: 38px;
  padding: 0 10px;
  border-radius: var(--r-sm);
  text-align: left;
}
.cmd-item.active { background: var(--bg-hover); box-shadow: inset 0 0 0 1px var(--border); }
.cmd-item:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.cmd-icon { color: var(--text-2); flex: none; }
.cmd-back { width: 24px; height: 24px; margin-left: -4px; display: grid; place-items: center; border-radius: var(--r-xs); color: var(--text-2); }
.cmd-back:hover { background: var(--bg-hover); color: var(--text); }
.cmd-back:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.cmd-swatch { flex: none; width: 24px; height: 16px; display: grid; place-items: center end; padding-right: 3px; border-radius: 4px; box-shadow: inset 0 0 0 1px var(--border-strong); }
.cmd-swatch i { width: 8px; height: 8px; border-radius: 50%; }
.cmd-thumb { width: 40px; flex: none; }
.cmd-emoji { width: 16px; text-align: center; flex: none; }
.cmd-label { flex: none; max-width: 60%; }
.cmd-hint { flex: 1; color: var(--text-3); font-size: var(--fs-sm); }
.cmd-kw { display: inline-flex; align-items: center; gap: 1px; flex: none; padding: 1px 6px 1px 4px; border-radius: 999px; background: var(--bg-active); color: var(--text-2); font-family: var(--font-mono); font-size: var(--fs-xs); }
.cmd-item .kbd-group, .cmd-item svg:last-child { margin-left: auto; }
.cmd-empty { padding: 32px 16px; text-align: center; color: var(--text-2); font-size: var(--fs-md); }
</style>
