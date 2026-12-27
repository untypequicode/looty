<script setup lang="ts">
import hljs from 'highlight.js/lib/core'
import pythonLang from 'highlight.js/lib/languages/python'
import 'katex/dist/katex.min.css'
import { FileWarning, NotebookText, Play, Plus, RotateCcw, Square } from 'lucide-vue-next'
import { useNotebookKernel, type NbOutput } from '~/composables/useNotebookKernel'
import type { ReaderProject } from '~/composables/useProjectReader'
import { projectResolver, renderMarkdown, type NbAttachments } from '~/editor/notebookMarkdown'
import { holdImages } from '~/editor/visitorMode'
import { useI18n } from '~/composables/useI18n'

/**
 * Notebook d'un portail que le visiteur modifie et exécute (ADR 0028) : Python dans son navigateur, dans un cadre isolé.
 * Rien n'est enregistré ; recharger la page rend le notebook publié.
 */
const props = defineProps<{ project: ReaderProject; files: { path: string; url: string; size: number; hash: string }[] }>()
const { t } = useI18n()
if (!hljs.getLanguage('python')) hljs.registerLanguage('python', pythonLang)
interface Cell { id: number; type: 'code' | 'text' | 'raw'; source: string; html: string; count: number | null; outputs: NbOutput[]; state: 'idle' | 'queued' | 'running' }
const join = (v: unknown) => (Array.isArray(v) ? v.join('') : String(v ?? ''))
const current = ref(props.project.main ?? props.project.notebooks[0] ?? null)
const cells = ref<Cell[]>([])
const failed = ref(false)
const loading = ref(true)
/** Un notebook R se lit, mais ce Python ne peut pas l'exécuter. */
const python = ref(true)
let seq = 0

const kernel = useNotebookKernel({
  isolated: true,
  list: async () => props.files.map((f) => ({ path: f.path, key: f.hash, size: f.size })),
  read: async (path) => {
    const f = props.files.find((x) => x.path === path)
    const r = f && await fetch(f.url, { credentials: 'same-origin' })
    return r && r.ok ? r.arrayBuffer() : null
  },
})
const { state, message } = kernel

async function open() {
  loading.value = true
  failed.value = false
  kernel.restart()
  try {
    const nb = JSON.parse(await props.project.notebook(current.value!)) as { cells?: { cell_type?: string; source?: unknown; attachments?: NbAttachments; execution_count?: number | null; outputs?: NbOutput[] }[]; metadata?: { language_info?: { name?: string }; kernelspec?: { language?: string } } }
    python.value = String(nb.metadata?.language_info?.name ?? nb.metadata?.kernelspec?.language ?? 'python').toLowerCase() === 'python'
    const resolve = projectResolver(current.value!, props.project.files, props.project.fileUrl)
    cells.value = (nb.cells ?? []).map((c) => {
      const source = join(c.source)
      const type = c.cell_type === 'markdown' ? 'text' : c.cell_type === 'raw' ? 'raw' : 'code'
      return { id: ++seq, type, source, html: type === 'text' ? holdImages(renderMarkdown(source, { attachments: c.attachments ?? null, resolve })) : '', count: c.execution_count ?? null, outputs: c.outputs ?? [], state: 'idle' }
    })
  } catch { failed.value = true } finally { loading.value = false }
}
watch(current, open, { immediate: true })

const highlight = (s: string) => hljs.highlight(s, { language: 'python', ignoreIllegals: true }).value + '\n'
let runs = 0
/** Change à chaque arrêt : une exécution d'avant n'écrit plus rien. */
let session = 0
async function run(c: Cell) {
  if (c.state !== 'idle') return
  const mine = session
  c.state = 'queued'
  const r = await kernel.run(c.source, (o) => { if (mine === session) { c.state = 'running'; c.outputs = o } })
  if (mine !== session) return
  c.outputs = r.outputs
  c.count = ++runs
  c.state = 'idle'
  return r.ok
}
async function runAll() {
  const mine = session
  for (const c of cells.value.filter((x) => x.type === 'code')) if (mine !== session || !(await run(c))) break
}
function stop() {
  session++
  runs = 0
  kernel.restart()
  for (const c of cells.value) c.state = 'idle'
}
function add() { cells.value.push({ id: ++seq, type: 'code', source: '', html: '', count: null, outputs: [], state: 'idle' }) }
const busy = computed(() => cells.value.some((c) => c.state !== 'idle'))
function onKey(e: KeyboardEvent, c: Cell) {
  if (e.key === 'Enter' && (e.shiftKey || e.ctrlKey || e.metaKey)) { e.preventDefault(); void run(c) }
}
</script>

<template>
  <div class="rn" data-testid="portal-notebook">
    <div class="rn-bar">
      <NotebookText :size="16" aria-hidden="true" />
      <select v-if="project.notebooks.length > 1" v-model="current" :aria-label="t('reader.pickNotebook')"><option v-for="p in project.notebooks" :key="p" :value="p">{{ p }}</option></select>
      <template v-if="python">
        <UiButton size="sm" variant="primary" :icon="Play" :disabled="busy || loading" data-testid="portal-run-all" @click="runAll">{{ t('portal.run.all') }}</UiButton>
        <UiButton v-if="busy" size="sm" :icon="Square" @click="stop">{{ t('portal.run.stop') }}</UiButton>
        <UiButton v-else size="sm" variant="ghost" :icon="RotateCcw" :disabled="state === 'off'" @click="stop">{{ t('portal.run.restart') }}</UiButton>
        <UiButton size="sm" variant="ghost" :icon="RotateCcw" @click="open">{{ t('portal.run.reset') }}</UiButton>
      </template>
      <span class="rn-state" role="status">{{ message || (state === 'starting' ? t('portal.run.starting') : '') }}</span>
    </div>
    <p class="rn-hint">{{ t(python ? 'portal.run.hint' : 'portal.run.onlyPython') }}</p>
    <UiEmpty v-if="failed" :icon="FileWarning" :title="t('reader.notebookFailed')" />
    <div v-else-if="loading" class="rn-wait"><UiSpinner /></div>
    <div v-for="c in cells" v-else :key="c.id" class="rn-cell" :class="c.type">
      <div v-if="c.type === 'text'" class="prose rn-md" v-html="c.html" />
      <pre v-else-if="c.type === 'raw'" class="rn-raw">{{ c.source }}</pre>
      <template v-else>
        <div class="rn-in">
          <button v-if="python" type="button" class="rn-run" :aria-label="t('portal.run.cell')" :disabled="c.state !== 'idle'" @click="run(c)"><UiSpinner v-if="c.state !== 'idle'" :size="14" /><Play v-else :size="14" /></button>
          <div class="rn-code">
            <div class="rn-grow">
              <pre aria-hidden="true"><code class="hljs" v-html="highlight(c.source)" /></pre>
              <textarea v-model="c.source" :readonly="!python" :aria-label="t('portal.run.code')" spellcheck="false" autocapitalize="off" autocomplete="off" @keydown="onKey($event, c)" />
            </div>
          </div>
        </div>
        <div v-if="c.outputs.length" class="rn-out"><NotebookOutput :outputs="c.outputs" /></div>
      </template>
    </div>
    <UiButton v-if="python && !loading && !failed" size="sm" variant="ghost" :icon="Plus" class="rn-add" @click="add">{{ t('portal.run.add') }}</UiButton>
  </div>
</template>

<style scoped>
.rn { display: flex; flex-direction: column; gap: 12px; }
.rn-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding-bottom: 10px; border-bottom: 1px solid var(--border); }
.rn-bar > svg { flex: none; color: var(--text-2); }
.rn-bar select { height: 30px; max-width: 100%; padding: 0 8px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text); font-family: var(--font-mono); font-size: var(--fs-sm); }
.rn-state { color: var(--text-2); font-size: var(--fs-sm); overflow-wrap: anywhere; }
.rn-hint { margin: 0; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
.rn-wait { display: grid; place-items: center; padding: 48px; }
.rn-md { font-size: 17px; line-height: 1.7; }
.rn-md :deep(img) { max-width: 100%; height: auto; }
.rn-in { display: flex; align-items: flex-start; gap: 8px; }
.rn-run { flex: none; display: grid; place-items: center; width: 32px; height: 36px; border-radius: var(--r-sm); color: var(--accent-text); }
.rn-run:hover:not(:disabled) { background: var(--bg-hover); }
.rn-run:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.rn-code { flex: 1; min-width: 0; overflow-x: auto; border: 1px solid var(--border-strong); border-radius: var(--r-md); background: var(--bg-card); }
.rn-code:focus-within { border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
/* Le texte saisi est posé sur le même texte coloré : la zone grandit avec lui. */
.rn-grow { position: relative; display: grid; min-width: 100%; width: max-content; }
.rn-grow pre, .rn-grow textarea { grid-area: 1 / 1; margin: 0; padding: 8px 12px; border: 0; font: var(--fs-md)/1.55 var(--font-mono, ui-monospace, monospace); white-space: pre; tab-size: 4; letter-spacing: 0; }
.rn-grow code { background: none; padding: 0; font: inherit; white-space: pre; }
.rn-grow textarea { width: 100%; height: 100%; resize: none; outline: none; overflow: hidden; background: none; color: transparent; caret-color: var(--text); }
.rn-raw { margin: 0; padding: 8px 12px; overflow-x: auto; color: var(--text-2); font: var(--fs-md)/1.55 var(--font-mono, monospace); }
.rn-out { margin: 6px 0 0 40px; overflow-x: auto; }
.rn-add { align-self: flex-start; }
@media (max-width: 639px) { .rn-out { margin-left: 0; } .rn-md { font-size: 16px; } }
@media (pointer: coarse) { .rn-run { width: 44px; height: 44px; } .rn-grow pre, .rn-grow textarea { font-size: 16px; } .rn-bar :deep(.btn), .rn-bar select { height: 40px; } }
</style>
