<script setup lang="ts">
import { EditorContent, Editor as VueEditor, type Editor } from '@tiptap/vue-3'
import * as Y from 'yjs'
import { History, RotateCcw, Bookmark, Pencil, Save } from 'lucide-vue-next'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { api, errorMessage } from '~/composables/api'
import { useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { signedVia } from '~/composables/useMcp'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { revisionExtensions } from '~/editor/extensions'
import { upgradeSources } from '~/editor/source'

/**
 * Historique des versions d'une page : liste des sessions d'édition et versions nommées,
 * aperçu fidèle (reconstruit depuis l'état Yjs) et restauration dans l'éditeur collaboratif.
 */
interface Revision { id: string; kind: 'auto' | 'manual' | 'restore'; label: string | null; title: string; created_by: string | null; author_name: string | null; via: string | null; created_at: string; updated_at: string; size: number }

const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ pageId: string; editor: Editor | null; canEdit: boolean; currentTitle: string }>()
const emit = defineEmits<{ restoreTitle: [title: string] }>()
const { member } = useWorkspace()
const { t, relativeTime, formatDateTime } = useI18n()
const qc = useQueryClient()

const key = computed(() => ['page-revisions', props.pageId])
const { data: revisions, isLoading } = useQuery({
  queryKey: key,
  queryFn: () => api<Revision[]>(`/api/pages/${props.pageId}/revisions`),
  enabled: open,
  staleTime: 0,
})
const selected = ref<string | null>(null)
watch(revisions, (list) => { if (list?.length && !list.some((r) => r.id === selected.value)) selected.value = list[0]!.id })
watch(open, (o) => { if (!o) selected.value = null })
const current = computed(() => revisions.value?.find((r) => r.id === selected.value))

// Aperçu : document Yjs reconstruit, éditeur en lecture seule recréé à chaque version.
const preview = shallowRef<Editor | null>(null)
const loadingPreview = ref(false)
watch(selected, async (id) => {
  preview.value?.destroy()
  preview.value = null
  if (!id) return
  loadingPreview.value = true
  try {
    const r = await api<{ yjs_state: string; title: string }>(`/api/pages/${props.pageId}/revisions/${id}`)
    if (selected.value !== id) return
    const doc = new Y.Doc()
    Y.applyUpdate(doc, Uint8Array.from(atob(r.yjs_state), (c) => c.charCodeAt(0)))
    preview.value = new VueEditor({ extensions: revisionExtensions(doc), editable: false, editorProps: { attributes: { class: 'prose doc-prose' } } })
  } catch (e) {
    toast.error(errorMessage(e))
  } finally { loadingPreview.value = false }
})
onBeforeUnmount(() => preview.value?.destroy())

const kindLabel = (r: Revision) => (r.label ? r.label : r.kind === 'restore' ? (r.via ? t('history.beforeVia', { client: r.via }) : t('history.beforeRestore')) : null)
const person = (r: Revision) => member(r.created_by ?? '')?.name ?? r.author_name ?? t('common.unknown')
const author = (r: Revision) => signedVia(person(r), r.via)

const restoring = ref(false)
async function restore() {
  const r = current.value
  if (!r || !preview.value || !props.editor) return
  if (!(await confirmDialog({ title: t('history.restoreTitle'), message: t('history.restoreHint', { time: formatDateTime(r.updated_at) }), confirmLabel: t('history.restore') }))) return
  restoring.value = true
  try {
    // Filet de sécurité : l'état actuel devient une version « avant restauration ».
    await api(`/api/pages/${props.pageId}/revisions`, { method: 'POST', body: { kind: 'restore' } })
    // Remplacement dans l'éditeur collaboratif : propagé à tous les participants.
    props.editor.commands.setContent(upgradeSources(preview.value.getJSON()), { emitUpdate: true })
    if (r.title && r.title !== props.currentTitle) emit('restoreTitle', r.title)
    toast.success(t('history.restored'))
    qc.invalidateQueries({ queryKey: key.value })
    open.value = false
  } catch (e) { toast.error(errorMessage(e)) } finally { restoring.value = false }
}

async function saveVersion() {
  const label = window.prompt(t('history.namePrompt'), '')
  if (label === null) return
  await api(`/api/pages/${props.pageId}/revisions`, { method: 'POST', body: { kind: 'manual', label: label || t('history.namedDefault') } })
  qc.invalidateQueries({ queryKey: key.value })
  toast.success(t('history.saved'))
}
async function rename(r: Revision) {
  const label = window.prompt(t('history.namePrompt'), r.label ?? '')
  if (label === null) return
  await api(`/api/pages/${props.pageId}/revisions/${r.id}`, { method: 'PATCH', body: { label: label || null } })
  qc.invalidateQueries({ queryKey: key.value })
}
</script>

<template>
  <UiDialog v-model:open="open" :title="t('history.title')" :width="1080">
    <div class="hd">
      <div class="hd-preview">
        <div v-if="loadingPreview && !preview" class="hd-empty"><UiSpinner /></div>
        <template v-else-if="preview && current">
          <h1 class="hd-title">{{ current.title || t('docs.untitled') }}</h1>
          <EditorContent :editor="preview" />
        </template>
        <div v-else-if="!isLoading" class="hd-empty"><History :size="22" /> {{ t('history.empty') }}</div>
      </div>
      <aside class="hd-list">
        <UiButton v-if="canEdit" size="sm" :icon="Save" class="hd-save" @click="saveVersion">{{ t('history.saveVersion') }}</UiButton>
        <div v-if="isLoading" class="hd-empty"><UiSpinner /></div>
        <div v-if="revisions?.length" class="hd-rows">
        <div v-for="(r, i) in revisions" :key="r.id" class="hd-row">
        <button class="hd-item" :class="{ on: r.id === selected }" :aria-pressed="r.id === selected" @click="selected = r.id">
          <span class="hd-when" :title="formatDateTime(r.updated_at)">{{ i === 0 ? t('history.latest') : relativeTime(r.updated_at) }}</span>
          <span class="hd-meta">
            <UiAvatar :name="person(r)" :size="16" />
            <span class="truncate">{{ author(r) }}</span>
          </span>
          <span v-if="kindLabel(r)" class="hd-badge" :class="r.kind"><Bookmark :size="11" /> {{ kindLabel(r) }}</span>
        </button>
        <UiButton v-if="canEdit" class="hd-rename" size="xs" variant="ghost" :icon="Pencil" :aria-label="t('history.rename')" @click="rename(r)" />
        </div>
        </div>
      </aside>
    </div>
    <template #footer>
      <span class="hd-hint">{{ t('history.hint') }}</span>
      <UiButton variant="ghost" @click="open = false">{{ t('common.close') }}</UiButton>
      <UiButton v-if="canEdit" variant="primary" :icon="RotateCcw" :loading="restoring" :disabled="!preview || !editor || revisions?.[0]?.id === selected" @click="restore">{{ t('history.restore') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.hd { display: grid; grid-template-columns: minmax(0, 1fr) 260px; gap: 16px; height: min(70vh, 720px); }
/* Aperçu : la page telle qu'elle était, sur le fond du document, dans un cadre calme. */
.hd-preview { overflow-y: auto; padding: 8px 32px 32px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg); }
.hd-title { font-family: var(--font-display); font-size: 30px; font-weight: 700; letter-spacing: -0.02em; line-height: 1.2; margin: 20px 0 12px; color: var(--text); }
/* Liste des versions : rangées à filet, l'heure en mono. */
.hd-list { overflow-y: auto; display: flex; flex-direction: column; min-height: 0; }
.hd-save { margin-bottom: 10px; align-self: flex-start; }
.hd-rows { border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); overflow: hidden; }
.hd-row { position: relative; }
.hd-row + .hd-row { border-top: 1px solid var(--border); }
.hd-item { width: 100%; display: flex; flex-direction: column; align-items: flex-start; gap: 4px; padding: 10px 16px; text-align: left; color: var(--text); transition: background var(--dur-fast); }
.hd-item:hover { background: var(--bg-hover); }
.hd-item.on { background: var(--bg-selected, var(--accent-soft)); }
.hd-item:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); }
.hd-when { font-weight: 600; font-size: var(--fs-md); }
.hd-meta { display: flex; align-items: center; gap: 6px; font-size: var(--fs-sm); color: var(--text-2); max-width: 100%; }
.hd-badge { display: inline-flex; align-items: center; gap: 4px; font-size: var(--fs-xs); font-weight: 500; padding: 1px 7px; border-radius: var(--r-full); background: var(--bg-active); color: var(--text-2); }
.hd-badge.manual { background: var(--accent-soft); color: var(--accent-text, var(--accent)); }
/* Renommer : visible au survol ou au focus, toujours sur écran tactile (atteignable au clavier). */
.hd-rename { position: absolute; top: 8px; right: 10px; opacity: 0; }
.hd-row:hover .hd-rename, .hd-row:focus-within .hd-rename { opacity: 1; }
@media (pointer: coarse) { .hd-rename { opacity: 1; } }
.hd-empty { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; height: 100%; color: var(--text-2); padding: 24px; font-size: var(--fs-md); }
.hd-empty svg { color: var(--text-3); }
.hd-hint { margin-right: auto; font-size: var(--fs-sm); color: var(--text-2); }
@media (max-width: 760px) { .hd { grid-template-columns: 1fr; grid-template-rows: 1fr 200px; } }
</style>
