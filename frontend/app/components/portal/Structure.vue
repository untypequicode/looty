<script setup lang="ts">
import { ArrowDown, ArrowUp, Eye, EyeOff, FilePlus2, GripVertical, IndentDecrease, IndentIncrease, Link2, MoreHorizontal, Pencil, SquareArrowOutUpRight, Trash2, Upload, X, Layers, FileArchive, Play, LayoutGrid } from 'lucide-vue-next'
import type { MenuItem } from '~/components/ui/Menu.vue'
import type { PortalNode, PreviewEntry } from '~/composables/usePortal'
import { computeMove } from '~/composables/treeMove'
import { flattenPortal, stepMove, type Placed, type Step } from '~/utils/portalTree'
import { PORTAL_ICONS } from './icons'
import { links } from '~/composables/useWorkspace'
import { promptDialog } from '~/composables/useConfirm'
import { fileSize } from '~/composables/useProjects'
import { useI18n } from '~/composables/useI18n'

/** Structure du portail : sections, pages propres et documents reliés, dans l'ordre où le visiteur les lira. */
/** `tilesHome` : l'accueil est en tuiles, chaque élément peut y être montré ou non. */
const props = defineProps<{ wsId: string; nodes: PortalNode[]; canEdit: boolean; pending: PreviewEntry[] | null; tilesHome?: boolean }>()
const emit = defineEmits<{
  update: [id: string, patch: { title?: string; parent_id?: string | null; position?: number; hidden?: boolean; with_subpages?: boolean; offer_sources?: boolean; runnable?: boolean; on_home?: boolean }]
  remove: [node: PortalNode]
  addPage: [parent: string]
  link: [parent: string]
  addFile: [parent: string]
}>()
const { t } = useI18n()
type Row = Placed<PortalNode>
const rows = computed<Row[]>(() => flattenPortal(props.nodes))
/** État de chaque élément à la prochaine publication. */
const states = computed(() => {
  const out = new Map<string, PreviewEntry>()
  const walk = (l: PreviewEntry[]) => { for (const e of l) { if (e.node_id) out.set(e.node_id, e); walk(e.children) } }
  walk(props.pending ?? [])
  return out
})
const name = (n: PortalNode) => n.title || n.source_title || states.value.get(n.id)?.title || (n.readable ? t('docs.untitled') : t('portal.row.unreadable'))
/** Masqué lui-même, ou rangé dans un élément masqué. */
const hiddenIds = computed(() => {
  const out = new Set<string>()
  for (const r of rows.value) if (r.hidden || (r.parent_id && out.has(r.parent_id))) out.add(r.id)
  return out
})
function chip(r: Row): { text: string; tone: string; hint?: string } | null {
  if (hiddenIds.value.has(r.id)) return r.hidden ? { text: t('portal.row.hidden'), tone: 'mute' } : null
  const s = states.value.get(r.id)
  if (!s || s.status === 'section' || s.status === 'unchanged') return null
  if (s.reason && s.reason !== 'excluded') return { text: t(`portal.reason.${s.reason}`), tone: 'warn', hint: t(`portal.status.${s.status}`) }
  return { text: t(`portal.status.${s.status}`), tone: s.status === 'new' ? 'new' : 'mute' }
}

const target = (r: PortalNode) => (!r.target_id ? null : r.kind === 'page' ? links.doc(r.workspace?.id ?? props.wsId, r.target_id) : r.kind === 'study' ? links.studySet(r.workspace?.id ?? props.wsId, r.target_id) : null)
async function rename(n: PortalNode) {
  const section = n.kind === 'section'
  const v = await promptDialog({ title: t(section ? 'portal.row.renameSection' : 'portal.row.rename'), message: !section && n.source_title ? t(n.workspace ? 'portal.row.originallyIn' : 'portal.row.originally', { title: n.source_title, space: n.workspace?.name ?? '' }) : undefined, initial: n.title ?? '', placeholder: section ? t('portal.row.sectionPlaceholder') : n.source_title || t('portal.row.titlePlaceholder'), confirmLabel: t('common.save'), maxlength: 200 })
  if (v !== null && (v || !section)) emit('update', n.id, { title: v })
}
function step(id: string, s: Step) {
  const m = stepMove(props.nodes, id, s)
  if (m) emit('update', id, { parent_id: m.parentId, position: m.position })
}
function menu(r: Row): MenuItem[] {
  const doc = r.kind !== 'section'
  /** Montrer plus d'un document d'un autre espace demande de pouvoir le modifier. */
  const mine = !r.workspace || !!r.can_edit
  return [
    ...(target(r) ? [{ label: t('portal.row.open'), icon: SquareArrowOutUpRight, onSelect: () => navigateTo(target(r)!) }] : []),
    ...(!props.canEdit ? [] : [
      ...(r.readable || states.value.get(r.id)?.title ? [{ label: t(doc ? 'portal.row.rename' : 'portal.row.renameSection'), icon: Pencil, onSelect: () => rename(r) }] : []),
      ...(r.kind === 'page' && !r.own && mine && (r.subpages || r.with_subpages) ? [{ label: t('portal.row.subpages'), icon: Layers, checked: r.with_subpages, onSelect: () => emit('update', r.id, { with_subpages: !r.with_subpages }) }] : []),
      ...(mine && r.type === 'notebook' ? [{ label: t('portal.row.runnable'), icon: Play, checked: r.runnable, onSelect: () => emit('update', r.id, { runnable: !r.runnable }) }] : []),
      ...(mine && ['latex', 'typst', 'notebook', 'site'].includes(r.type) ? [{ label: t('portal.row.sources'), icon: FileArchive, checked: r.offer_sources, onSelect: () => emit('update', r.id, { offer_sources: !r.offer_sources }) }] : []),
      ...(props.tilesHome ? [{ label: t('portal.row.onHome'), icon: LayoutGrid, checked: r.on_home, onSelect: () => emit('update', r.id, { on_home: !r.on_home }) }] : []),
      { label: t(r.hidden ? 'portal.row.show' : 'portal.row.hide'), icon: r.hidden ? Eye : EyeOff, onSelect: () => emit('update', r.id, { hidden: !r.hidden }) },
      { divider: true },
      { label: t('portal.add.pageHere'), icon: FilePlus2, onSelect: () => emit('addPage', r.id) },
      { label: t('portal.add.linkHere'), icon: Link2, onSelect: () => emit('link', r.id) },
      { label: t('portal.add.fileHere'), icon: Upload, onSelect: () => emit('addFile', r.id) },
      { divider: true },
      { label: t('portal.row.up'), icon: ArrowUp, disabled: r.first, onSelect: () => step(r.id, 'up') },
      { label: t('portal.row.down'), icon: ArrowDown, disabled: r.last, onSelect: () => step(r.id, 'down') },
      { label: t('portal.row.indent'), icon: IndentIncrease, disabled: r.first, onSelect: () => step(r.id, 'indent') },
      { label: t('portal.row.outdent'), icon: IndentDecrease, disabled: !r.parent_id, onSelect: () => step(r.id, 'outdent') },
      { divider: true },
      { label: t(r.own ? 'portal.row.deletePage' : r.kind === 'file' ? 'portal.row.deleteFile' : doc ? 'portal.row.remove' : 'portal.row.removeSection'), icon: r.own || r.kind === 'file' ? Trash2 : X, danger: true, onSelect: () => emit('remove', r) },
    ]),
  ]
}

// --- Glisser-déposer : avant, dedans, après ---
const dragging = ref<string | null>(null)
const over = ref<{ id: string; zone: 'before' | 'inside' | 'after' } | null>(null)
const MIME = 'application/x-looty-portal-node'
function onDragStart(e: DragEvent, id: string) {
  e.dataTransfer!.setData(MIME, id)
  e.dataTransfer!.effectAllowed = 'move'
  dragging.value = id
}
function onDragOver(e: DragEvent, id: string) {
  if (!dragging.value || !e.dataTransfer?.types.includes(MIME)) return
  e.preventDefault()
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect()
  const y = (e.clientY - box.top) / box.height
  over.value = { id, zone: y < 0.28 ? 'before' : y > 0.72 ? 'after' : 'inside' }
}
function onDrop(e: DragEvent) {
  const id = dragging.value
  const o = over.value
  dragging.value = over.value = null
  if (!id || !o || !e.dataTransfer?.types.includes(MIME)) return
  const m = computeMove(props.nodes.map((n) => ({ ...n })), id, o.id, o.zone)
  if (m) emit('update', id, { parent_id: m.parentId, position: m.position })
}
</script>

<template>
  <ul class="st" data-testid="portal-structure">
    <li
      v-for="r in rows" :key="r.id" class="st-row" :class="{ head: r.kind === 'section', off: hiddenIds.has(r.id), lifted: dragging === r.id, [`drop-${over?.zone}`]: over?.id === r.id }"
      :style="{ '--d': r.depth }" :draggable="canEdit" :data-node="r.id"
      @dragstart="onDragStart($event, r.id)" @dragend="dragging = over = null" @dragover="onDragOver($event, r.id)" @dragleave="over = null" @drop.prevent="onDrop"
    >
      <GripVertical v-if="canEdit" :size="14" class="st-grip" aria-hidden="true"><title>{{ t('portal.row.drag') }}</title></GripVertical>
      <span v-if="r.icon" class="st-emoji" aria-hidden="true">{{ r.icon }}</span>
      <component :is="PORTAL_ICONS[r.type] ?? PORTAL_ICONS.page" v-else :size="16" :stroke-width="1.8" class="st-ic" aria-hidden="true" />
      <NuxtLink v-if="target(r)" :to="target(r)!" class="st-name" draggable="false">{{ name(r) }}</NuxtLink>
      <span v-else class="st-name" :class="{ faint: !r.readable }">{{ name(r) }}</span>
      <span v-if="r.with_subpages && r.subpages" class="st-sub">{{ t('portal.row.withSubpages', { count: r.subpages }) }}</span>
      <span v-if="r.size !== undefined" class="st-sub">{{ fileSize(r.size) }}</span>
      <span v-if="r.offer_sources && ['latex', 'typst', 'notebook', 'site'].includes(r.type)" class="st-sub">{{ t('portal.row.withSources') }}</span>
      <span v-if="r.runnable && r.type === 'notebook'" class="st-sub">{{ t('portal.row.canRun') }}</span>
      <span v-if="tilesHome && !r.on_home" class="st-sub">{{ t('portal.row.offHome') }}</span>
      <UiTooltip v-if="(r.kind === 'page' || r.kind === 'study') && r.readable && !r.own" :text="r.workspace ? t('portal.fromSpace', { name: r.workspace.name }) : t('portal.row.linked')"><Link2 :size="13" class="st-kind" :aria-label="r.workspace ? t('portal.fromSpace', { name: r.workspace.name }) : t('portal.row.linked')" /></UiTooltip>
      <span v-if="r.workspace" class="st-sub st-from">{{ r.workspace.name }}</span>
      <span class="st-end">
        <span v-if="chip(r)" class="st-chip" :class="chip(r)!.tone" :title="chip(r)!.hint">{{ chip(r)!.text }}</span>
        <UiMenu v-if="menu(r).length" :items="menu(r)" placement="bottom-end" :width="260"><button type="button" class="st-more" :aria-label="t('portal.row.more', { title: name(r) })"><MoreHorizontal :size="16" /></button></UiMenu>
      </span>
    </li>
  </ul>
</template>

<style scoped>
.st { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.st-row { position: relative; display: flex; align-items: center; gap: 9px; min-height: 42px; padding: 4px 6px 4px calc(10px + var(--d) * 22px); color: var(--text); }
.st-row + .st-row { border-top: 1px solid var(--border); }
.st-row:hover { background: var(--bg-hover); }
.st-row.lifted { opacity: .45; }
.st-row.drop-inside { background: var(--accent-soft); box-shadow: inset 0 0 0 1px var(--border-focus); }
.st-row.drop-before::before, .st-row.drop-after::after { content: ''; position: absolute; z-index: 1; left: calc(10px + var(--d) * 22px); right: 8px; height: 2px; border-radius: 2px; background: var(--accent); }
.st-row.drop-before::before { top: -1px; }
.st-row.drop-after::after { bottom: -1px; }
.st-grip { flex: none; margin-left: -4px; color: var(--text-4); cursor: grab; }
.st-row:hover .st-grip { color: var(--text-2); }
.st-ic { flex: none; color: var(--text-3); }
.st-emoji { flex: none; width: 16px; text-align: center; font-size: 14px; }
.st-name { min-width: 0; color: var(--text); text-decoration: none; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; border-radius: var(--r-xs); font-size: var(--fs-lg); }
a.st-name:hover { text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--border-strong); }
.st-name:focus-visible, .st-more:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.head .st-name { font-weight: 600; }
.off .st-name, .off .st-ic, .off .st-emoji { color: var(--text-2); opacity: .75; }
.st-sub { flex: none; color: var(--text-2); font-size: var(--fs-sm); }
.st-from { max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.st-kind { flex: none; color: var(--text-3); }
.st-end { margin-left: auto; flex: none; display: flex; align-items: center; gap: 6px; }
.st-chip { display: inline-flex; align-items: center; height: 20px; padding: 0 7px; border-radius: var(--r-xs); border: 1px solid var(--border-strong); color: var(--text-2); font-size: 11.5px; font-weight: 500; white-space: nowrap; }
.st-chip.new { border-color: transparent; background: var(--accent-soft); color: var(--accent-text); }
.st-chip.warn { border-color: transparent; background: var(--orange-soft); color: var(--text); }
.st-more { width: 30px; height: 30px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-2); }
.st-more:hover { background: var(--bg-active); color: var(--text); }
@media (pointer: coarse) { .st-grip { display: none; } .st-row { min-height: 48px; } .st-more { width: 44px; height: 44px; } }
@media (max-width: 639px) { .st-row { padding-left: calc(12px + var(--d) * 14px); } .st-sub, .st-kind { display: none; } .st-name { white-space: normal; overflow-wrap: anywhere; } }
</style>
