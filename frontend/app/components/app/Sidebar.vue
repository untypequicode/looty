<script setup lang="ts">
import {
  NotebookPen, Home, FileText, CalendarDays, Mail, Search, Plus, ChevronRight, Star, Kanban,
  MoreHorizontal, Pencil, Trash2, Link2, PanelLeftClose, EyeOff, ArrowRight, Settings, Keyboard, BookOpen, PencilLine, PanelLeftDashed,
  FolderCode, HardDrive, Eye, PenTool, LockKeyhole, UsersRound, Wrench, Pin, CircleQuestionMark, Sparkles, LifeBuoy, X,
} from 'lucide-vue-next'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { useWorkspace, links, wsKeys } from '~/composables/useWorkspace'
import { usePersonalSpace } from '~/composables/usePersonal'
import { usePersonal } from '~/composables/usePersonalItems'
import { draggingPage, useMovePage } from '~/composables/useMovePage'
import { api } from '~/composables/api'
import { useQueryClient } from '@tanstack/vue-query'
import { useAccess } from '~/composables/useAccess'
import { useSidebarLayout, useSidebarVersion } from '~/composables/useSidebarLayout'
import { docsSite } from '~/utils/docsSite'
import { usePages } from '~/composables/usePages'
import { useBoards } from '~/composables/useBoards'
import { useReadingMode } from '~/composables/useReadMode'
import { useUi, notepadOpen } from '~/composables/useUi'
import { presence } from '~/composables/useRealtime'
import { following } from '~/composables/useRealtime'
import { useOpenAside } from '~/composables/useOpenAside'
import { useAuth } from '~/composables/useAuth'
import { toast } from '~/composables/useToast'
import { translate as t } from '~/composables/useI18n'

const { wsId, boards, pages, members, guests, isGuest, workspace } = useWorkspace()
const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform)
const isPersonalSpace = computed(() => !!workspace.data.value?.personal)
const { can } = useAccess(wsId)
// Documents : le rôle les montre, ou des pages sont partagées individuellement (invités, rôles sans documents).
const seesSomeDocs = computed(() => can.value.seeDocs || isGuest.value || (pages.data.value?.length ?? 0) > 0)
const { reading, toggleReading, canToggle } = useReadingMode(wsId)
const canEditDocs = computed(() => can.value.editDocs)
const canManageBoards = computed(() => can.value.manageBoards)

// --- Barre latérale personnalisable (par espace) ---
const { items: navItems, tools, sections, customizeOpen, sb, save, move: movePin, hideSection } = useSidebarLayout(wsId, { favorites: () => !isGuest.value, boards: () => can.value.seeBoards, docs: () => seesSomeDocs.value })
/** Sections visibles, dans l'ordre choisi. */
const sectionOrder = computed(() => Object.entries(sections.value).filter(([, v]) => v !== undefined).sort((a, b) => a[1]! - b[1]!).map(([k]) => k))
const { legacy, offered, setLegacy, dismiss } = useSidebarVersion()
const toolsUnread = computed(() => tools.value.reduce((n, i) => n + (i.badge ?? 0), 0))
const route = useRoute()
/** Tiroir replié : l'écran ouvert y reste visible. */
const shownTools = computed(() => (sectionsCollapsed.value.tools === false ? tools.value : tools.value.filter((i) => route.path === i.to || (!i.exact && route.path.startsWith(`${i.to}/`)))))

// Clic droit (ou touche Menu) sur un lien ou un titre de section.
const barMenuAt = ref<{ x: number; y: number } | null>(null)
const barMenuOpen = ref(false)
const barMenu = ref<MenuItem[]>([])
function openBarMenu(e: MouseEvent, items: MenuItem[]) {
  if (isGuest.value) return
  e.preventDefault()
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
  barMenuAt.value = e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : { x: r.left + 24, y: r.bottom }
  barMenu.value = [...items, { divider: true }, { label: t('sidebarLayout.customize'), icon: PanelLeftDashed, onSelect: () => (customizeOpen.value = true) }]
  barMenuOpen.value = true
}
function withUndo(message: string, change: () => unknown) {
  const before = sb.value
  change()
  toast(message, { action: { label: t('trash.undo'), run: () => save(before) } })
}
const navMenu = (e: MouseEvent, it: { key: string; label: string; to: string }, inBar: boolean) => openBarMenu(e, [
  ...openAside(it.to),
  inBar
    ? { label: legacy.value ? t('sidebarLayout.hide') : t('shell.toTools'), icon: EyeOff, onSelect: () => withUndo(t(legacy.value ? 'shell.hidden' : 'shell.movedToTools', { name: it.label }), () => movePin(it.key, false)) }
    : { label: t('shell.pin'), icon: Pin, onSelect: () => movePin(it.key, true) },
])
const sectionMenu = (e: MouseEvent, key: string, name: string) => openBarMenu(e, [
  { label: t('shell.hideSection'), icon: EyeOff, onSelect: () => withUndo(t('shell.hidden', { name }), () => hideSection(key)) },
])

const helpOpen = ref(false)
const helpMenu = computed<MenuItem[]>(() => [
  { label: t('nav.shortcuts'), icon: Keyboard, shortcut: '?', onSelect: () => (shortcutsOpen.value = true) },
  ...(isGuest.value ? [] : [{ label: t('sidebarLayout.customize'), icon: PanelLeftDashed, onSelect: () => (customizeOpen.value = true) }]),
  ...(canToggle.value ? [{ label: t('shell.readMode'), icon: BookOpen, checked: reading.value, shortcut: ['mod', 'shift', 'E'], onSelect: toggleReading }] : []),
  ...(isGuest.value ? [] : [{ label: t('trash.title'), icon: Trash2, onSelect: () => navigateTo(`/w/${wsId.value}/trash`) }]),
  { divider: true },
  { label: t('releases.whatsNew'), icon: Sparkles, onSelect: () => navigateTo(`/w/${wsId.value}/whats-new`) },
  { label: t('shell.documentation'), icon: LifeBuoy, onSelect: () => window.open(docsSite('use/'), '_blank', 'noopener') },
])
function tryNew() {
  setLegacy(false)
  toast(t('shell.newBarOn'), { duration: 8000, action: { label: t('trash.undo'), run: () => setLegacy(true) } })
}
const { tree, favorites, createAndOpen } = usePages()
const { renameBoard, deleteBoard } = useBoards()
const cardFor = ref<string | null>(null)
const moreOpen = ref(false)
const { commandOpen, createBoardOpen, createBoardIn, sectionsCollapsed, sidebarCollapsed, sidebarOpen, shortcutsOpen } = useUi()
const { user } = useAuth()

function toggleSection(k: string) {
  sectionsCollapsed.value = { ...sectionsCollapsed.value, [k]: !sectionsCollapsed.value[k] }
}

// Avatars visibles avant le compteur « +N » (rangée à part : la barre d'icônes reste fixe).
const PRESENCE_MAX = 8
const online = computed(() =>
  [...(members.data.value ?? []), ...(guests.data.value ?? [])].filter((m) => presence.value[m.user_id] && m.user_id !== user.value?.id),
)

// Renommage en ligne d'un tableau
const renamingBoard = ref<string | null>(null)
const boardDraft = ref('')
function startRenameBoard(id: string, name: string) {
  renamingBoard.value = id
  boardDraft.value = name
  nextTick(() => (document.querySelector('.board-rename') as HTMLInputElement | null)?.select())
}
async function commitRenameBoard() {
  const id = renamingBoard.value
  renamingBoard.value = null
  const b = boards.data.value?.find((x) => x.id === id)
  if (id && b && boardDraft.value.trim() && boardDraft.value.trim() !== b.name) await renameBoard(id, boardDraft.value.trim())
}

const openAside = useOpenAside(wsId)
const { setPersonal } = usePersonal()
function boardMenu(b: { id: string; name: string; private_to?: string | null }): MenuItem[] {
  // Partagé ↔ personnel : l'auteur le rend personnel, le propriétaire le repartage.
  const personalItem: MenuItem[] = isPersonalSpace.value ? [] : b.private_to
    ? [{ label: t('personalItem.makeShared'), icon: UsersRound, onSelect: () => setPersonal('board', b.id, false) }]
    : canManageBoards.value ? [{ label: t('personalItem.makePersonal'), icon: LockKeyhole, onSelect: () => setPersonal('board', b.id, true, b.name) }] : []
  return [
    ...openAside(links.board(wsId.value, b.id)),
    { label: t('common.copyLink'), icon: Link2, onSelect: () => { navigator.clipboard.writeText(location.origin + links.board(wsId.value, b.id)); toast.success(t('common.linkCopied')) } },
    ...(canManageBoards.value
      ? [
          { label: t('common.rename'), icon: Pencil, onSelect: () => startRenameBoard(b.id, b.name) },
          ...personalItem,
          { divider: true },
          { label: t('common.delete'), icon: Trash2, danger: true, onSelect: () => deleteBoard(b) },
        ]
      : []),
  ]
}
const boardMenuOpen = ref<Record<string, boolean>>({})

// Ferme le tiroir mobile à la navigation
watch(() => route.fullPath, () => (sidebarOpen.value = false))

// --- Espace perso : raccourcis, tableaux et documents racine, création directe ---
const personal = usePersonalSpace()
const personalLinks = computed(() => {
  const id = personal.id.value
  return [
    { icon: Home, label: t('nav.home'), to: links.home(id) },
    { icon: CalendarDays, label: t('calendar.title'), to: links.calendar(id) },
    { icon: Mail, label: t('nav.mail'), to: links.mail(id) },
    { icon: FolderCode, label: t('projects.title'), to: `/w/${id}/projects` },
    { icon: HardDrive, label: t('drive.title'), to: `/w/${id}/drive` },
    { icon: PenTool, label: t('canvas.section'), to: `/w/${id}/canvas` },
  ]
})
// Accès rapide : quelques tableaux, puis les documents modifiés le plus récemment.
const recent = <T extends { updated_at?: string }>(l: T[] | undefined) => [...(l ?? [])].sort((x, y) => (y.updated_at ?? '').localeCompare(x.updated_at ?? ''))
const personalBoards = computed(() => recent(personal.boards.data.value).slice(0, 4))
// Documents : arborescence dépliable complète (AppPersonalTree) ; « Tout voir » pour les tableaux en plus.
const personalMore = computed(() => (personal.boards.data.value?.length ?? 0) > personalBoards.value.length)
const personalAddOpen = ref(false)
const qc = useQueryClient()
async function newPersonalDoc() {
  const id = personal.id.value
  const page = await api<{ id: string }>(`/api/workspaces/${id}/pages`, { method: 'POST', body: { title: '' } })
  qc.invalidateQueries({ queryKey: wsKeys.pages(id) })
  await navigateTo(links.doc(id, page.id))
}
function newPersonalBoard() {
  createBoardIn.value = personal.id.value
  createBoardOpen.value = true
}
const personalAdd = computed<MenuItem[]>(() => [
  { label: t('docs.new'), icon: FileText, onSelect: newPersonalDoc },
  { label: t('board.new'), icon: Kanban, onSelect: newPersonalBoard },
  { label: t('projects.new'), icon: FolderCode, onSelect: () => navigateTo(`/w/${personal.id.value}/projects`) },
])

// Glisser une page de l'espace courant sur « Espace perso » l'y déplace (sous-pages comprises).
const { move: crossMove, moveStudy } = useMovePage()
const personalDrop = ref(false)
const acceptsPersonalDrop = () => !!draggingPage.value && draggingPage.value.ws !== personal.id.value
function onPersonalOver(e: DragEvent) {
  if (!acceptsPersonalDrop()) return
  e.preventDefault()
  personalDrop.value = true
}
async function onPersonalDrop() {
  personalDrop.value = false
  const from = draggingPage.value
  draggingPage.value = null
  if (from && from.ws !== personal.id.value) await (from.study ? moveStudy : crossMove)(from.ws, from.id, personal.id.value)
}

// Dépôt d'une page à la racine de l'arbre
const rootDrop = ref(false)
const { moveToRoot } = usePages()
async function onRootDrop(e: DragEvent) {
  rootDrop.value = false
  const id = e.dataTransfer?.getData('application/x-looty-page')
  if (!id) return
  // Page d'un autre espace (perso) : elle arrive à la racine de celui-ci.
  const from = draggingPage.value
  draggingPage.value = null
  if (from && from.id === id && from.ws !== wsId.value) return (from.study ? moveStudy : crossMove)(from.ws, id, wsId.value)
  await moveToRoot(id)
}
</script>

<template>
  <nav class="sidebar" :aria-label="t('nav.main')">
    <!-- Marque, espace et recherche, comme la maquette validée. -->
    <div class="sb-top">
      <NuxtLink :to="links.home(wsId)" class="sb-brand" :aria-label="t('nav.home')"><AppLogoMark :size="22" /><span class="sb-word">Looty</span></NuxtLink>
      <div class="spacer" />
      <AppWorkspaceMenu class="sb-ws" />
      <UiTooltip :text="t('nav.collapseSidebar')" shortcut="[">
        <UiButton class="collapse-btn" variant="ghost" size="sm" :icon="PanelLeftClose" @click="sidebarCollapsed = true" />
      </UiTooltip>
    </div>
    <div class="sb-find">
      <button class="sb-search" @click="commandOpen = true">
        <Search :size="14" /><span>{{ t('nav.search') }}</span><kbd>{{ isMac ? '⌘ K' : 'Ctrl K' }}</kbd>
      </button>
      <AppCreateMenu />
    </div>

    <div class="sb-scroll">
      <div class="sb-group">
        <AppSidebarItem v-for="it in navItems" :key="it.key" :to="it.to" :icon="it.icon" :label="it.label" :badge="it.badge" :exact="it.exact" @contextmenu="navMenu($event, it, true)" />
        <template v-if="tools.length">
          <button class="sb-tools" :aria-expanded="sectionsCollapsed.tools === false" @click="sectionsCollapsed = { ...sectionsCollapsed, tools: sectionsCollapsed.tools === false }">
            <Wrench :size="15" :stroke-width="1.9" class="sb-tools-icon" />
            <span class="truncate">{{ t('shell.tools') }}</span>
            <span v-if="toolsUnread && sectionsCollapsed.tools !== false" class="sb-tools-badge" :aria-label="t('shell.toolsUnread', { n: toolsUnread })">{{ toolsUnread }}</span>
            <ChevronRight :size="13" class="sb-tools-chevron" :class="{ open: sectionsCollapsed.tools === false }" />
          </button>
          <AppSidebarItem v-for="it in shownTools" :key="it.key" :to="it.to" :icon="it.icon" :label="it.label" :badge="it.badge" :exact="it.exact" :depth="1" @contextmenu="navMenu($event, it, false)">
            <template v-if="!isGuest" #actions>
              <button class="sb-act" :aria-label="t('shell.pinName', { name: it.label })" :title="t('shell.pin')" @click="movePin(it.key, true)"><Pin :size="13" /></button>
            </template>
          </AppSidebarItem>
        </template>
      </div>

      <!-- Favoris -->
      <template v-for="sec in sectionOrder" :key="sec">
      <!-- Espace perso : propre au compte, joignable depuis chaque espace -->
      <section
        v-if="sec === 'personal' && personal.id.value && !personal.inside.value" class="sb-section sb-personal" :class="{ dropping: personalDrop }"
        @dragover="onPersonalOver" @dragleave.self="personalDrop = false" @drop.prevent="onPersonalDrop"
      >
        <div class="sb-section-head" @contextmenu="sectionMenu($event, 'personal', t('personal.title'))">
          <button class="sb-section-title" @click="toggleSection('personal')">
            <span>{{ t('personal.title') }}</span>
            <ChevronRight :size="12" class="sb-chevron" :class="{ open: !sectionsCollapsed.personal }" />
          </button>
          <NuxtLink v-if="!legacy" :to="links.home(personal.id.value)" class="sb-section-open" :aria-label="t('shell.openPersonal')" :title="t('shell.openPersonal')"><ArrowRight :size="14" /></NuxtLink>
          <UiMenu v-model:open="personalAddOpen" :items="personalAdd" placement="bottom-start">
            <button class="sb-section-add" :aria-label="t('personal.new')"><Plus :size="14" /></button>
          </UiMenu>
        </div>
        <div v-show="!sectionsCollapsed.personal" class="sb-group">
          <div v-if="legacy" class="sb-perso-links">
            <UiTooltip v-for="l in personalLinks" :key="l.to" :text="l.label">
              <NuxtLink :to="l.to" class="sb-perso-link" :aria-label="l.label"><component :is="l.icon" :size="15" :stroke-width="1.9" /></NuxtLink>
            </UiTooltip>
          </div>
          <AppSidebarItem v-for="b in personalBoards" :key="b.id" :to="links.board(personal.id.value, b.id)" :icon="Kanban" :label="b.name" />
          <AppShellScope :ws="personal.id.value"><AppPersonalTree /></AppShellScope>
          <div v-if="personalDrop" class="sb-drop-hint">{{ t('move.dropHere') }}</div>
          <AppSidebarItem v-if="personalMore" :to="links.home(personal.id.value)" :icon="MoreHorizontal" :label="t('personal.all')" />
          <button v-if="!personalBoards.length && !personal.pages.data.value?.length" class="sb-hint" @click="newPersonalDoc()">
            <Plus :size="14" /> {{ t('personal.createFirst') }}
          </button>
        </div>
      </section>

      <section v-else-if="sec === 'favorites' && favorites.length" class="sb-section">
        <button class="sb-section-head" @click="toggleSection('favorites')" @contextmenu="sectionMenu($event, 'favorites', t('nav.favorites'))">
          <span>{{ t('nav.favorites') }}</span>
          <ChevronRight :size="12" class="sb-chevron" :class="{ open: !sectionsCollapsed.favorites }" />
        </button>
        <div v-show="!sectionsCollapsed.favorites" class="sb-group">
          <AppSidebarItem v-for="p in favorites" :key="p.id" :to="links.doc(wsId, p.id)" :emoji="p.icon" :icon="Star" :label="p.title || t('docs.untitled')" />
        </div>
      </section>

      <!-- Tableaux -->
      <section v-else-if="sec === 'boards'" class="sb-section">
        <div class="sb-section-head" @contextmenu="sectionMenu($event, 'boards', t('nav.boards'))">
          <button class="sb-section-title" @click="toggleSection('boards')">
            <span>{{ t('nav.boards') }}</span>
            <ChevronRight :size="12" class="sb-chevron" :class="{ open: !sectionsCollapsed.boards }" />
          </button>
          <button v-if="canManageBoards" class="sb-section-add" :aria-label="t('board.new')" @click="createBoardOpen = true"><Plus :size="14" /></button>
        </div>
        <div v-show="!sectionsCollapsed.boards" class="sb-group sb-boards">
          <template v-for="b in boards.data.value ?? []" :key="b.id">
            <div v-if="renamingBoard === b.id" class="sb-rename-row">
              <Kanban :size="15" class="faint" />
              <input v-model="boardDraft" class="board-rename" @keydown.enter="commitRenameBoard" @keydown.esc="renamingBoard = null" @blur="commitRenameBoard" />
            </div>
            <AppSidebarItem
              v-else
              :to="links.board(wsId, b.id)"
              :icon="b.private_to ? LockKeyhole : Kanban"
              :label="b.name"
              @dblclick.prevent="canManageBoards && startRenameBoard(b.id, b.name)"
              @contextmenu.prevent="boardMenuOpen[b.id] = true"
            >
              <template #actions>
                <UiMenu v-model:open="boardMenuOpen[b.id]" :items="boardMenu(b)">
                  <button class="sb-act" :aria-label="t('common.more')"><MoreHorizontal :size="14" /></button>
                </UiMenu>
              </template>
            </AppSidebarItem>
          </template>
          <button v-if="!(boards.data.value ?? []).length && canManageBoards" class="sb-hint" @click="createBoardOpen = true">
            <Plus :size="14" /> {{ t('board.createFirst') }}
          </button>
        </div>
      </section>

      <!-- Documents -->
      <section v-else-if="sec === 'docs'" class="sb-section">
        <div class="sb-section-head" @contextmenu="sectionMenu($event, 'docs', t('nav.docs'))">
          <button class="sb-section-title" @click="toggleSection('docs')">
            <span>{{ t('nav.docs') }}</span>
            <ChevronRight :size="12" class="sb-chevron" :class="{ open: !sectionsCollapsed.docs }" />
          </button>
          <DocNewMenu v-if="canEditDocs" placement="bottom-start"><button class="sb-section-add" :aria-label="t('docs.new')"><Plus :size="14" /></button></DocNewMenu>
        </div>
        <div
          v-show="!sectionsCollapsed.docs"
          class="sb-group tree"
          :class="{ 'root-drop': rootDrop }"
          @dragover.self.prevent="rootDrop = true"
          @dragleave.self="rootDrop = false"
          @drop.self.prevent="onRootDrop"
        >
          <AppPageTreeItem v-for="n in tree" :key="n.id" :node="n" />
          <button v-if="!tree.length && canEditDocs" class="sb-hint" @click="createAndOpen()">
            <Plus :size="14" /> {{ t('docs.createFirst') }}
          </button>
        </div>
      </section>
      </template>
    </div>

    <div v-if="offered" class="sb-new">
      <span>{{ t('shell.newBar') }}</span>
      <UiButton size="xs" @click="tryNew">{{ t('shell.tryNewBar') }}</UiButton>
      <button class="sb-act" :aria-label="t('common.close')" @click="dismiss"><X :size="13" /></button>
    </div>
    <div class="sb-bottom">
      <div v-if="online.length" class="sb-presence">
        <UiPopover v-for="m in online.slice(0, PRESENCE_MAX)" :key="m.user_id" :open="cardFor === m.user_id" :width="300" placement="top-start" @update:open="(o: boolean) => (cardFor = o ? m.user_id : null)">
          <template #trigger>
            <button class="sb-avatar" :class="{ idle: presence[m.user_id]?.status === 'idle', followed: following === m.user_id, guest: m.role === 'guest' }" :aria-label="m.name" :title="presence[m.user_id]?.following === user?.id ? `${m.name} · ${t('presence.followsYou')}` : m.name">
              <UiAvatar :name="m.name" :src="m.avatar_url" :size="22" online ring />
              <span v-if="presence[m.user_id]?.following === user?.id" class="sb-follower"><Eye :size="8" /></span>
            </button>
          </template>
          <AppMemberCard :member="m" :presence="presence[m.user_id]" @close="cardFor = null" />
        </UiPopover>
        <UiPopover v-if="online.length > PRESENCE_MAX" v-model:open="moreOpen" :width="260" placement="top-start">
          <template #trigger><button class="faint sb-more">+{{ online.length - PRESENCE_MAX }}</button></template>
          <div class="sb-online">
            <AppPresenceRow v-for="m in online" :key="m.user_id" :member="m" :presence="presence[m.user_id]!" @select="moreOpen = false; navigateTo(`/w/${wsId}/activity?user=${m.user_id}`)" />
          </div>
        </UiPopover>
      </div>
      <template v-if="legacy">
      <div class="spacer" />
      <UiTooltip v-if="canToggle" :text="reading ? t('readMode.toEdit') : t('readMode.toRead')" :shortcut="['mod', 'shift', 'E']" placement="top">
        <UiButton variant="ghost" size="sm" :icon="reading ? PencilLine : BookOpen" :class="{ 'rm-on': reading }" :aria-pressed="reading" :aria-label="reading ? t('readMode.toEdit') : t('readMode.toRead')" @click="toggleReading" />
      </UiTooltip>
      <UiTooltip :text="t('notepad.open')" :shortcut="['mod', 'alt', 'N']" placement="top">
        <UiButton variant="ghost" size="sm" :icon="NotebookPen" :class="{ 'rm-on': notepadOpen }" :aria-pressed="notepadOpen" :aria-label="t('notepad.open')" @click="notepadOpen = !notepadOpen" />
      </UiTooltip>
      <UiTooltip :text="t('trash.title')" placement="top">
        <UiButton variant="ghost" size="sm" :icon="Trash2" :to="`/w/${wsId}/trash`" :aria-label="t('trash.title')" />
      </UiTooltip>
      <UiTooltip :text="t('sidebarLayout.customize')" placement="top">
        <UiButton variant="ghost" size="sm" :icon="PanelLeftDashed" :aria-label="t('sidebarLayout.customize')" @click="customizeOpen = true" />
      </UiTooltip>
      <UiTooltip :text="t('nav.shortcuts')" shortcut="?" placement="top">
        <UiButton variant="ghost" size="sm" :icon="Keyboard" @click="shortcutsOpen = true" />
      </UiTooltip>
      <UiTooltip :text="t('nav.settings')" placement="top">
        <UiButton variant="ghost" size="sm" :icon="Settings" :to="links.settings(wsId)" />
      </UiTooltip>
      </template>
      <template v-else>
        <NuxtLink :to="links.settings(wsId)" class="sb-settings"><Settings :size="15" :stroke-width="1.9" /><span class="truncate">{{ t('nav.settings') }}</span></NuxtLink>
        <UiTooltip :text="t('notepad.open')" :shortcut="['mod', 'alt', 'N']" placement="top">
          <button class="sb-foot" :class="{ 'rm-on': notepadOpen }" :aria-pressed="notepadOpen" :aria-label="t('notepad.open')" @click="notepadOpen = !notepadOpen"><NotebookPen :size="16" /></button>
        </UiTooltip>
        <UiMenu v-model:open="helpOpen" :items="helpMenu" placement="top-end" :width="270">
          <button class="sb-foot sb-help" :aria-label="t('shell.help')" :title="t('shell.help')" aria-haspopup="menu" :aria-expanded="helpOpen"><CircleQuestionMark :size="16" /></button>
        </UiMenu>
      </template>
    </div>
    <UiMenu v-model:open="barMenuOpen" :items="barMenu" :virtual-rect="barMenuAt" :width="230" />
    <AppSidebarCustomize v-model:open="customizeOpen" />
  </nav>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  height: 100%;
  width: var(--sidebar-w);
  background: var(--bg-sidebar);
  border-right: 1px solid var(--border);
  padding-top: var(--safe-top);
}
.sb-top {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 8px 8px 4px 8px;
  min-height: 46px;
}
.sb-scroll { flex: 1; overflow-y: auto; padding: 4px 8px 12px; }
.sb-group { display: flex; flex-direction: column; gap: 1px; }
.sb-section { margin-top: 14px; }
.sb-section-head {
  display: flex;
  align-items: center;
  width: 100%;
  height: 26px;
  padding: 0 4px 0 9px;
  color: var(--text-3);
  font-size: 11px;
  font-weight: 600;
}
.sb-section-title, button.sb-section-head { display: flex; align-items: center; gap: 4px; flex: 1; height: 100%; color: inherit; text-align: left; }
.sb-section-head:hover { color: var(--text-2); }
.sb-chevron { transition: transform var(--dur) var(--ease); opacity: 0; }
.sb-section-head:hover .sb-chevron { opacity: 1; }
.sb-chevron.open { transform: rotate(90deg); }
.sb-section-add {
  width: 22px;
  height: 22px;
  display: grid;
  place-items: center;
  border-radius: var(--r-xs);
  color: var(--text-3);
  opacity: 0;
  transition: opacity var(--dur-fast);
}
.sb-section:hover .sb-section-add { opacity: 1; }
.sb-section-add:hover { background: var(--bg-active); color: var(--text); }
.sb-act { width: 22px; height: 22px; display: grid; place-items: center; border-radius: var(--r-xs); color: var(--text-3); }
.sb-act:hover { background: var(--bg-active); color: var(--text); }
.sb-hint {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 28px;
  padding: 0 8px;
  color: var(--text-3);
  border-radius: var(--r-sm);
  font-size: var(--fs-md);
}
.sb-hint:hover { background: var(--bg-hover); color: var(--text-2); }
.sb-rename-row { display: flex; align-items: center; gap: 8px; height: 28px; padding: 0 8px; }
.board-rename {
  flex: 1;
  min-width: 0;
  height: 22px;
  padding: 0 6px;
  border: 1px solid var(--border-focus);
  border-radius: var(--r-xs);
  background: var(--bg-input);
  outline: none;
}
.sb-personal { border-radius: var(--r-sm); transition: background var(--dur-fast), box-shadow var(--dur-fast); }
.sb-personal.dropping { background: var(--accent-soft); box-shadow: inset 0 0 0 1.5px var(--accent); }
.sb-drop-hint { padding: 6px 8px; font-size: var(--fs-sm); color: var(--accent); }
.sb-perso-links { display: flex; gap: 2px; padding: 2px 4px 4px; }
.sb-perso-link { width: 30px; height: 28px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-3); transition: background var(--dur-fast), color var(--dur-fast); }
.sb-perso-link:hover { background: var(--bg-hover); color: var(--text); }
.sb-tools { display: flex; align-items: center; gap: 9px; width: 100%; height: 30px; padding: 0 9px; border-radius: var(--r-md); color: var(--text-2); font-size: var(--fs-md); font-weight: 500; text-align: left; transition: background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease); }
.sb-tools:hover { background: var(--bg-hover); color: var(--text); }
.sb-tools > .truncate { flex: 1; }
.sb-tools-icon, .sb-tools-chevron { flex: none; color: var(--text-3); }
.sb-tools-chevron { transition: transform var(--dur) var(--ease); }
.sb-tools-chevron.open { transform: rotate(90deg); }
.sb-tools-badge { min-width: 18px; height: 18px; padding: 0 5px; display: grid; place-items: center; border-radius: var(--r-full); background: var(--accent); color: var(--text-on-accent); font-size: 10.5px; font-weight: 600; }
.sb-section-open { width: 22px; height: 22px; display: grid; place-items: center; border-radius: var(--r-xs); color: var(--text-3); }
.sb-section-open:hover { background: var(--bg-active); color: var(--text); }
.sb-settings { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; height: 30px; padding: 0 9px; border-radius: var(--r-md); color: var(--text-2); font-size: var(--fs-md); font-weight: 500; }
.sb-foot { width: 30px; height: 30px; display: grid; place-items: center; border-radius: var(--r-md); color: var(--text-2); }
.sb-settings:hover, .sb-foot:hover { background: var(--bg-hover); color: var(--text); }
.sb-foot.rm-on { color: var(--accent); background: var(--accent-soft); }
.sb-new { display: flex; align-items: center; gap: 6px; margin: 0 8px 8px; padding: 6px 6px 6px 10px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); color: var(--text-2); font-size: var(--fs-sm); }
.sb-new > span { flex: 1; min-width: 0; }
.sb-tools:focus-visible, .sb-settings:focus-visible, .sb-foot:focus-visible, .sb-section-open:focus-visible, .sb-act:focus-visible { outline: 2px solid var(--border-focus); outline-offset: -2px; }
.tree { min-height: 8px; border-radius: var(--r-sm); }
.tree.root-drop { box-shadow: inset 0 -2px 0 var(--accent); }
.rm-on { color: var(--accent); background: var(--accent-soft); }
.sb-bottom {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 2px;
  padding: 8px;
  padding-bottom: calc(8px + var(--safe-bottom));
  border-top: 1px solid var(--border);
}
/* Rangée à part au-dessus des icônes : le nombre de personnes connectées ne pousse plus les boutons. */
.sb-presence { flex: 1 0 100%; display: flex; align-items: center; min-width: 0; padding: 2px 4px 6px; }
.sb-avatar { display: block; border-radius: 50%; transition: transform var(--dur-fast); }
.sb-avatar:hover { transform: translateY(-2px); position: relative; z-index: 1; }
.sb-avatar.idle { opacity: .55; }
/* Invité (pages partagées) */
.sb-avatar.guest { box-shadow: 0 0 0 1.5px var(--bg-sidebar, var(--bg)), 0 0 0 2.5px var(--text-4, var(--text-3)); }
.sb-avatar.followed { box-shadow: 0 0 0 2px var(--accent); }
.sb-avatar { position: relative; }
/* Cette personne me suit */
.sb-follower { position: absolute; right: -3px; top: -3px; width: 13px; height: 13px; display: grid; place-items: center; border-radius: 50%; background: var(--accent); color: var(--text-on-accent); box-shadow: 0 0 0 1.5px var(--bg-sidebar, var(--bg)); }
.sb-online { padding: 6px; max-height: 360px; overflow-y: auto; }
.sb-presence > * + * { margin-left: -4px; }
.sb-more { font-size: var(--fs-sm); margin-left: 6px; }
@media (pointer: coarse) {
  .sb-section-add, .sb-chevron { opacity: 1; }
  .sb-tools, .sb-settings { height: 38px; font-size: var(--fs-lg); }
  .sb-foot { width: 38px; height: 38px; }
  .sb-section-open { width: 32px; height: 32px; }
}
@media (max-width: 1023px) {
  .collapse-btn { display: none; }
}

.sb-brand { display: flex; align-items: center; gap: 8px; padding: 2px 4px; border-radius: var(--r-sm); color: var(--text); min-width: 0; }
.sb-word { font-family: var(--font-display); font-weight: 650; font-size: 16px; letter-spacing: -0.02em; }
.sb-top :deep(.ws-trigger .ws-logo), .sb-top :deep(.ws-trigger .avatar) { display: none; }
.sb-top :deep(.ws-trigger) { gap: 4px; padding: 0 6px; color: var(--text-2); max-width: 120px; }
.sb-top :deep(.ws-name) { font-size: var(--fs-sm); }
.sb-find { display: flex; align-items: center; gap: 6px; margin: 6px 10px 10px; }
.sb-search { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; padding: 0 10px; height: 32px; border-radius: var(--r-md); background: var(--bg-hover); color: var(--text-3); font-size: var(--fs-md); text-align: left; }
.sb-search:hover { background: var(--bg-active); color: var(--text-2); }
.sb-search span { flex: 1; }
.sb-search kbd { font-family: var(--font-mono); font-size: var(--fs-xs); color: var(--text-3); background: none; border: 0; }
</style>
