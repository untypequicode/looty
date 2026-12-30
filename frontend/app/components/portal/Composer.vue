<script setup lang="ts">
import { Eye, FilePlus2, HardDrive, Upload, FolderPlus, Link2, PanelsTopLeft, Send, TriangleAlert, FolderTree, Palette, KeyRound, History, ChartColumn, MessageSquareText } from 'lucide-vue-next'
import type { Page } from '~/types'
import { usePortal, type PortalNode } from '~/composables/usePortal'
import { useStudySets } from '~/composables/useStudy'
import { usePages } from '~/composables/usePages'
import { links, useWorkspace } from '~/composables/useWorkspace'
import { promptDialog } from '~/composables/useConfirm'
import { fileSize } from '~/composables/useProjects'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { useI18n } from '~/composables/useI18n'

/** Composition d'un portail (GLOSSARY, ADR 0028) : ce qu'il contient, à quoi il ressemble, qui l'ouvre, et sa publication. */
const props = defineProps<{ page: Page; canEdit: boolean }>()
const { t, relativeTime, formatDateTime } = useI18n()
const route = useRoute()
const { wsId, pages } = useWorkspace()
const studies = useStudySets(wsId)
const { createPage, updatePage, deletePage } = usePages()
const id = computed(() => props.page.id)
const { query, portal, pending, preview, publish, addNode, updateNode, removeNode, setLook, saveCss, putLogo, removeLogo, cut, resume, renewAddress, addFiles, copyFromDrive, setAccess, setOptions, setQuota, restore, approveMessage, removeMessage, sources, refresh } = usePortal(wsId, id)
/** Droit du serveur, et mode d'édition des documents de la personne. */
const editable = computed(() => props.canEdit && !!portal.value?.can_edit)

type Tab = 'content' | 'look' | 'access' | 'versions' | 'messages' | 'visits'
const tab = computed<Tab>({
  get: () => (['look', 'access', 'versions', 'messages', 'visits'].includes(String(route.query.tab)) ? (route.query.tab as Tab) : 'content'),
  set: (v) => { void navigateTo({ query: { ...route.query, tab: v === 'content' ? undefined : v } }, { replace: true }) },
})
const tabs = computed(() => [
  { value: 'content' as const, label: t('portal.tabs.content'), icon: FolderTree },
  { value: 'look' as const, label: t('portal.tabs.look'), icon: Palette },
  { value: 'access' as const, label: t('portal.tabs.access'), icon: KeyRound },
  { value: 'versions' as const, label: t('portal.tabs.versions'), icon: History },
  { value: 'messages' as const, label: portal.value?.messages_pending ? `${t('portal.tabs.messages')} (${portal.value.messages_pending})` : t('portal.tabs.messages'), icon: MessageSquareText },
  { value: 'visits' as const, label: t('portal.tabs.visits'), icon: ChartColumn },
])

// Petit écran : les onglets défilent, celui qui est ouvert reste visible.
const tabsEl = ref<{ $el: HTMLElement } | null>(null)
watch([tab, tabsEl], async () => { await nextTick(); tabsEl.value?.$el.querySelector('.active')?.scrollIntoView({ block: 'nearest', inline: 'center' }) })

const state = computed(() => {
  const p = portal.value
  if (!p) return null
  if (p.online) return { tone: 'on', label: t('portal.state.online'), hint: t(p.published_by ? 'portal.state.published' : 'portal.state.publishedNoName', { n: p.version ?? 1, time: relativeTime(p.published_at!), name: p.published_by ?? '' }) }
  if (p.ended) return { tone: 'off', label: t('portal.state.ended'), hint: t('portal.state.endedHint', { date: formatDateTime(p.closes_at!) }) }
  if (p.must_publish) return { tone: 'off', label: t('portal.state.offline'), hint: t('portal.state.mustPublish') }
  if (p.version === null) return { tone: 'off', label: t('portal.state.never'), hint: t('portal.state.neverHint') }
  return { tone: 'off', label: t('portal.state.cut'), hint: t('portal.state.cutHint') }
})
const changes = computed(() => {
  const d = pending.data.value
  if (!d || portal.value?.version === null) return null
  const n = (d.counts.new ?? 0) + (d.counts.changed ?? 0) + d.removed.length
  return n ? t('portal.state.changes', { count: n }) : d.site_changed ? t('portal.state.siteChanges') : t('portal.state.upToDate')
})

// --- Ajouter ---
const linkOpen = ref(false)
const linkParent = ref<string | null>(null)
const busy = ref(false)
function openLink(parent: string | null = null) { linkParent.value = parent; linkOpen.value = true }
async function link(items: { kind: 'page' | 'study'; id: string }[], withSubpages: boolean) {
  busy.value = true
  try {
    for (const i of items) await addNode({ kind: i.kind, target_id: i.id, parent_id: linkParent.value, with_subpages: i.kind === 'page' && withSubpages })
    linkOpen.value = false
  } catch { /* message déjà montré ; les précédents sont reliés */ } finally { busy.value = false }
}
// --- Fichiers : envoyés, ou copiés depuis le Drive ---
const picker = ref<HTMLInputElement | null>(null)
const driveOpen = ref(false)
const uploading = ref(false)
function pickFiles(parent: string | null = null) { linkParent.value = parent; picker.value?.click() }
async function onFiles(list: FileList | null) {
  const files = Array.from(list ?? [])
  if (!files.length) return
  uploading.value = true
  try { await addFiles(files, linkParent.value) } catch { /* message déjà montré */ } finally { uploading.value = false; if (picker.value) picker.value.value = '' }
}
async function fromDrive(ids: string[]) {
  busy.value = true
  try { for (const f of ids) await copyFromDrive(f, null); driveOpen.value = false } catch { /* message déjà montré */ } finally { busy.value = false }
}
const fileMenu = computed<MenuItem[]>(() => [
  { label: t('portal.add.upload'), icon: Upload, onSelect: () => pickFiles() },
  { label: t('portal.add.fromDrive'), icon: HardDrive, onSelect: () => (driveOpen.value = true) },
])
async function changeQuota() {
  const v = await promptDialog({ title: t('portal.quota.title'), message: t('portal.quota.hint'), initial: String(Math.round((portal.value?.quota.limit ?? 0) / 1048576)), confirmLabel: t('common.save'), maxlength: 7 })
  const mb = Number(v)
  if (v && Number.isInteger(mb)) await setQuota(mb).catch(() => {})
}
async function addSection() {
  const title = await promptDialog({ title: t('portal.row.sectionPrompt'), placeholder: t('portal.row.sectionPlaceholder'), confirmLabel: t('common.add'), maxlength: 200 })
  if (title) await addNode({ kind: 'section', title }).catch(() => {})
}
/** Page propre : une page de l'espace rangée sous le portail, ouverte pour l'écrire. */
async function addPage(parent: string | null = null) {
  const p = await createPage({ parentId: id.value })
  if (parent) {
    const fresh = await query.refetch()
    const node = fresh.data?.nodes.find((n) => n.target_id === p.id)
    if (node) await updateNode(node.id, { parent_id: parent }).catch(() => {})
  }
  await navigateTo(links.doc(wsId.value, p.id))
}
async function remove(n: PortalNode) {
  if (n.own && n.target_id) {
    const page = pages.data.value?.find((p) => p.id === n.target_id)
    if (page && await deletePage(page)) await removeNode(n.id).catch(() => {})
  } else await removeNode(n.id).catch(() => {})
}
const publishOpen = ref(false)
const title = ref(props.page.title)
const focused = ref(false)
watch(() => props.page.title, (v) => { if (!focused.value) title.value = v })
async function saveTitle() {
  focused.value = false
  if (title.value.trim() !== props.page.title) { await updatePage(id.value, { title: title.value.trim() }); void pending.refetch() }
}
const logoUrl = computed(() => (portal.value?.appearance.logo ? `/api/workspaces/${wsId.value}/portals/${id.value}/logo/${portal.value.appearance.logo}` : null))
</script>

<template>
  <div class="pz">
    <UiEmpty v-if="query.isError.value" :icon="PanelsTopLeft" :title="t('portal.loadError')"><UiButton @click="query.refetch()">{{ t('portal.publishing.retry') }}</UiButton></UiEmpty>
    <div v-else class="pz-col">
      <header class="pz-head">
        <input v-model="title" class="pz-title" :readonly="!editable" :placeholder="t('portal.untitled')" :aria-label="t('portal.untitled')" maxlength="255" @focus="focused = true" @blur="saveTitle" @keydown.enter="($event.target as HTMLInputElement).blur()" />
        <div v-if="portal && state" class="pz-state">
          <span class="pz-dot" :class="state.tone" aria-hidden="true" />
          <span><b>{{ state.label }}</b> <span class="pz-hint">{{ state.hint }}</span></span>
          <span v-if="changes" class="pz-hint pz-changes">{{ changes }}</span>
          <span v-if="portal.online && portal.closes_at" class="pz-hint pz-changes">{{ t('portal.state.until', { date: formatDateTime(portal.closes_at) }) }}</span>
        </div>
        <div v-else class="skeleton" style="height: 18px; width: 260px; margin: 6px 0" />
        <div v-if="portal?.can_edit" class="pz-actions">
          <UiButton variant="primary" :icon="Send" :disabled="!portal.can_publish" :title="portal.can_publish ? undefined : t('portal.access.noRight')" data-testid="portal-publish" @click="publishOpen = true">{{ t('portal.publish') }}</UiButton>
          <UiButton :icon="Eye" :to="`/w/${wsId}/portal/${id}`">{{ t('portal.preview') }}</UiButton>
          <UiButton v-if="portal.online && portal.url" variant="ghost" :to="portal.url" target="_blank" external>{{ t('portal.open') }}</UiButton>
        </div>
        <UiButton v-else-if="portal?.online && portal.url" :to="portal.url" target="_blank" external>{{ t('portal.open') }}</UiButton>
        <p v-if="portal?.personal" class="pz-warn"><TriangleAlert :size="15" /> {{ t('portal.state.personalHint') }}</p>
      </header>

      <UiSegmented v-if="portal?.can_edit" ref="tabsEl" v-model="tab" :options="tabs" class="pz-tabs" />

      <template v-if="!portal"><div v-for="n in 4" :key="n" class="skeleton" style="height: 42px; margin-bottom: 8px" /></template>
      <template v-else-if="tab === 'content' || !portal.can_edit">
        <div v-if="editable && portal.nodes.length" class="pz-add">
          <UiButton size="sm" :icon="FilePlus2" @click="addPage()">{{ t('portal.add.page') }}</UiButton>
          <UiButton size="sm" :icon="Link2" @click="openLink()">{{ t('portal.add.link') }}</UiButton>
          <UiMenu :items="fileMenu"><UiButton size="sm" :icon="Upload" :loading="uploading">{{ t('portal.add.file') }}</UiButton></UiMenu>
          <UiButton size="sm" :icon="FolderPlus" @click="addSection">{{ t('portal.add.section') }}</UiButton>
        </div>
        <PortalStructure v-if="portal.nodes.length" :ws-id="wsId" :nodes="portal.nodes" :can-edit="editable" :pending="pending.data.value?.entries ?? null" :tiles-home="portal.appearance.home === 'tiles'" @update="(n, p) => updateNode(n, p).catch(() => {})" @remove="remove" @add-page="addPage" @link="openLink" @add-file="pickFiles" />
        <UiEmpty v-else :icon="PanelsTopLeft" :title="t('portal.empty')" :description="t(editable ? 'portal.emptyHint' : 'portal.readerHint')">
          <template v-if="editable">
            <UiButton variant="primary" :icon="FilePlus2" @click="addPage()">{{ t('portal.add.page') }}</UiButton>
            <UiButton :icon="Link2" @click="openLink()">{{ t('portal.add.link') }}</UiButton>
          </template>
        </UiEmpty>
        <p v-if="editable && portal.nodes.length" class="pz-quota">{{ t('portal.quota.used', { used: fileSize(portal.quota.used), total: fileSize(portal.quota.limit) }) }} <button v-if="portal.quota.can_change" type="button" @click="changeQuota">{{ t('portal.quota.change') }}</button></p>
        <input ref="picker" type="file" multiple hidden data-testid="portal-files" @change="onFiles(($event.target as HTMLInputElement).files)" />
      </template>
      <PortalLookPanel v-else-if="tab === 'look'" :look="portal.appearance" :nodes="portal.nodes" :can-edit="editable" :logo-url="logoUrl" :css-allowed="portal.css_allowed" :save-css="saveCss" @change="(l) => setLook(l).catch(() => {})" @logo="(f) => putLogo(f).catch(() => {})" @remove-logo="removeLogo().catch(() => {})" />
      <PortalVersionsPanel v-else-if="tab === 'versions'" :ws-id="wsId" :portal="portal" :restore="restore" />
      <PortalMessagesPanel v-else-if="tab === 'messages'" :ws-id="wsId" :portal="portal" :can-edit="editable" :set-options="setOptions" :approve="approveMessage" :remove="removeMessage" />
      <PortalVisitsPanel v-else-if="tab === 'visits'" :ws-id="wsId" :portal="portal" />
      <PortalAccessPanel v-else :portal="portal" :refresh="refresh" :renew="renewAddress" :cut="cut" :resume="resume" :set-access="setAccess" :set-options="setOptions" />
    </div>
    <PortalLinkDialog v-if="portal" v-model:open="linkOpen" :pages="pages.data.value ?? []" :studies="studies.data.value ?? []" :portal-id="id" :nodes="portal.nodes" :sources="sources" :busy="busy" @link="link" />
    <PortalDriveDialog v-model:open="driveOpen" :ws-id="wsId" :busy="busy" @copy="fromDrive" />
    <PortalPublishDialog v-if="portal" v-model:open="publishOpen" :portal="portal" :preview="preview" :publish="publish" />
  </div>
</template>

<style scoped>
.pz { flex: 1; min-height: 0; overflow-y: auto; }
.pz-col { max-width: 860px; margin: 0 auto; padding: 40px 32px 96px; }
.pz-head { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; margin-bottom: 28px; }
.pz-title { width: 100%; padding: 0; border: 0; outline: none; background: none; color: var(--text); font-family: var(--font-display); font-size: 28px; font-weight: 600; line-height: 1.25; letter-spacing: -.02em; border-radius: var(--r-xs); }
.pz-title:focus-visible:not([readonly]) { box-shadow: 0 2px 0 var(--border-focus); }
.pz-title::placeholder { color: var(--text-3); }
.pz-state { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 10px; line-height: 1.5; }
.pz-state b { font-weight: 600; }
.pz-hint { color: var(--text-2); }
.pz-changes::before { content: '·'; margin-right: 10px; }
.pz-dot { flex: none; width: 9px; height: 9px; border-radius: 50%; background: var(--text-3); }
.pz-dot.on { background: var(--green); }
.pz-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 12px; }
.pz-warn { display: flex; align-items: center; gap: 8px; margin: 10px 0 0; padding: 8px 12px; border-radius: var(--r-md); background: var(--orange-soft); }
.pz-warn svg { flex: none; }
.pz-tabs { margin-bottom: 24px; max-width: 100%; overflow-x: auto; }
.pz-tabs :deep(.seg-btn) { flex: none; white-space: nowrap; }
.pz-add { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 12px; }
.pz-quota { margin: 14px 0 0; color: var(--text-2); font-size: var(--fs-sm); }
.pz-quota button { color: var(--accent-text); text-decoration: underline; text-underline-offset: 3px; border-radius: var(--r-xs); }
.pz-quota button:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
@media (max-width: 639px) { .pz-tabs :deep(svg) { display: none; } .pz-col { padding: 24px 16px 80px; } .pz-title { font-size: 24px; } .pz-changes::before { display: none; } .pz-changes { flex-basis: 100%; padding-left: 19px; } }
</style>
