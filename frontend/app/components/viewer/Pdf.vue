<script setup lang="ts">
import { ZoomIn, ZoomOut, Maximize, Minimize, Download, ChevronUp, ChevronDown, FileWarning, ScanLine } from 'lucide-vue-next'
import type { PDFDocumentLoadingTask, PDFDocumentProxy, RenderTask } from 'pdfjs-dist'

/**
 * Lecteur PDF intégré (pdf.js) : rendu paresseux des pages visibles,
 * zoom (ajusté à la largeur par défaut), navigation, plein écran, téléchargement.
 */
const props = withDefaults(defineProps<{
  src: string; name?: string; height?: string
  /** Adresse de téléchargement, si elle diffère de `src`. */
  download?: string
  /** Aperçu recompilé sans cesse : une nouvelle version remplace la précédente sur place, sans revenir en haut. */
  live?: boolean
}>(), { height: '560px' })
const emit = defineEmits<{
  loaded: []
  /** Double clic sur une page : hauteur en points depuis le haut. */
  locate: [page: number, y: number]
}>()

const root = ref<HTMLElement | null>(null)
const scroller = ref<HTMLElement | null>(null)
const pagesEl = ref<HTMLElement | null>(null)
const doc = shallowRef<PDFDocumentProxy | null>(null)
const numPages = ref(0)
const current = ref(1)
const scale = ref(1)
const fitWidth = ref(true)
const error = ref(false)
const loading = ref(true)
const fullscreen = ref(false)
const rendered = new Map<number, number>() // page -> scale rendue
const tasks = new Map<number, RenderTask>() // rendus en cours, annulés avant d'en relancer un
let loadingTask: PDFDocumentLoadingTask | null = null
let observer: IntersectionObserver | null = null
let baseWidth = 612
const ratio = ref(1.294)
let attempt = 0

async function load() {
  const mine = ++attempt
  const swap = props.live && !!doc.value
  loading.value = !swap
  error.value = false
  try {
    const pdfjs = await import('pdfjs-dist')
    pdfjs.GlobalWorkerOptions.workerSrc = new URL('pdfjs-dist/build/pdf.worker.min.mjs', import.meta.url).toString()
    // Document précédent (changement de fichier) : libère le worker et la mémoire.
    if (!swap) await release()
    // Pas de formulaires XFA (contenu dynamique).
    const task = pdfjs.getDocument({ url: props.src, enableXfa: false })
    if (!swap) loadingTask = task
    const next = await task.promise
    if (swap && mine === attempt) await release()
    if (mine !== attempt) { await task.destroy(); return }
    loadingTask = task
    doc.value = next
    numPages.value = doc.value.numPages
    const first = await doc.value.getPage(1)
    const vp = first.getViewport({ scale: 1 })
    baseWidth = vp.width
    ratio.value = vp.height / vp.width
    await nextTick()
    applyFit()
    setupPages()
    emit('loaded')
  } catch (e) {
    if (mine !== attempt) return
    console.error('PDF load failed', e)
    error.value = !doc.value
  } finally {
    if (mine === attempt) loading.value = false
  }
}

function applyFit() {
  if (fitWidth.value && scroller.value) scale.value = Math.max(0.3, (scroller.value.clientWidth - 32) / baseWidth)
}

function setupPages() {
  observer?.disconnect()
  rendered.clear()
  observer = new IntersectionObserver((entries) => {
    for (const e of entries) {
      const n = Number((e.target as HTMLElement).dataset.page)
      if (e.isIntersecting) renderPage(n)
      if (e.intersectionRatio > 0.5) current.value = n
    }
  }, { root: scroller.value, rootMargin: '400px 0px', threshold: [0, 0.5] })
  pagesEl.value?.querySelectorAll('.pdf-page').forEach((el) => observer!.observe(el))
}

async function renderPage(n: number) {
  if (!doc.value || rendered.get(n) === scale.value) return
  rendered.set(n, scale.value)
  const page = await doc.value.getPage(n)
  const dpr = Math.min(window.devicePixelRatio || 1, 2)
  const viewport = page.getViewport({ scale: scale.value * dpr })
  const wrap = pagesEl.value?.querySelector(`[data-page="${n}"]`) as HTMLElement | null
  const canvas = wrap?.querySelector('canvas')
  if (!canvas) return
  // Un même canvas ne peut pas servir à deux rendus simultanés (zoom pendant un rendu).
  tasks.get(n)?.cancel()
  // En direct, la page est dessinée à part puis copiée : l'ancienne reste visible jusque-là.
  const target = props.live ? document.createElement('canvas') : canvas
  target.width = viewport.width
  target.height = viewport.height
  const task = page.render({ canvas: target, viewport })
  tasks.set(n, task)
  try {
    await task.promise
    if (target !== canvas) {
      canvas.width = target.width
      canvas.height = target.height
      canvas.getContext('2d')?.drawImage(target, 0, 0)
    }
  } catch (e) {
    if ((e as Error)?.name !== 'RenderingCancelledException') console.error('PDF render failed', e)
  } finally {
    if (tasks.get(n) === task) tasks.delete(n)
  }
}

async function release() {
  for (const t of tasks.values()) t.cancel()
  tasks.clear()
  const t = loadingTask
  loadingTask = null
  doc.value = null
  await t?.destroy().catch(() => {})
}

const pageStyle = computed(() => ({ width: `${baseWidth * scale.value}px`, height: `${baseWidth * scale.value * ratio.value}px` }))

function zoom(f: number) {
  fitWidth.value = false
  scale.value = Math.min(4, Math.max(0.3, scale.value * f))
}
function fit() { fitWidth.value = true; applyFit() }
watch(scale, () => nextTick(() => {
  rendered.clear()
  pagesEl.value?.querySelectorAll('.pdf-page').forEach((el) => {
    const r = el.getBoundingClientRect()
    const s = scroller.value!.getBoundingClientRect()
    if (r.bottom > s.top - 400 && r.top < s.bottom + 400) renderPage(Number((el as HTMLElement).dataset.page))
  })
}))
function goto(n: number) {
  const el = pagesEl.value?.querySelector(`[data-page="${Math.min(numPages.value, Math.max(1, n))}"]`)
  el?.scrollIntoView({ block: 'start', behavior: 'smooth' })
}
const pageEl = (n: number) => pagesEl.value?.querySelector<HTMLElement>(`[data-page="${n}"]`)
/** Amène un endroit du PDF à l'écran, sans bouger s'il est déjà bien visible. */
async function reveal(n: number, y: number) {
  const el = pageEl(n)
  const box = scroller.value
  if (!doc.value || !el || !box) return
  const page = await doc.value.getPage(n)
  const top = el.offsetTop + (y / page.getViewport({ scale: 1 }).height) * el.offsetHeight - box.scrollTop
  if (top > box.clientHeight * 0.08 && top < box.clientHeight * 0.85) return
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  box.scrollTo({ top: box.scrollTop + top - box.clientHeight * 0.3, behavior: still ? 'auto' : 'smooth' })
}
async function onDoubleClick(e: MouseEvent, n: number) {
  const el = pageEl(n)
  if (!doc.value || !el) return
  const r = el.getBoundingClientRect()
  const page = await doc.value.getPage(n)
  emit('locate', n, ((e.clientY - r.top) / r.height) * page.getViewport({ scale: 1 }).height)
}
defineExpose({ reveal })
async function toggleFullscreen() {
  if (document.fullscreenElement) await document.exitFullscreen()
  else await root.value?.requestFullscreen()
}
function onFs() { fullscreen.value = document.fullscreenElement === root.value; nextTick(() => { applyFit() }) }

let ro: ResizeObserver | null = null
onMounted(() => {
  load()
  document.addEventListener('fullscreenchange', onFs)
  ro = new ResizeObserver(() => applyFit())
  if (scroller.value) ro.observe(scroller.value)
})
onBeforeUnmount(() => {
  attempt++
  observer?.disconnect()
  ro?.disconnect()
  document.removeEventListener('fullscreenchange', onFs)
  release()
})
watch(() => props.src, load)
</script>

<template>
  <div ref="root" class="pdf" :class="{ fullscreen }" :style="{ height: fullscreen ? '100vh' : height }" contenteditable="false">
    <div class="pdf-bar">
      <span class="pdf-name truncate">{{ name || src.split('/').pop() }}</span>
      <span class="spacer" />
      <template v-if="numPages">
        <button class="pdf-btn" :disabled="current <= 1" @click="goto(current - 1)"><ChevronUp :size="14" /></button>
        <span class="pdf-page-n tabular">{{ current }} / {{ numPages }}</span>
        <button class="pdf-btn" :disabled="current >= numPages" @click="goto(current + 1)"><ChevronDown :size="14" /></button>
        <span class="sep" />
        <button class="pdf-btn" :title="$t('viewer.zoomOut')" @click="zoom(1 / 1.2)"><ZoomOut :size="14" /></button>
        <span class="pdf-zoom tabular">{{ Math.round(scale * 100) }}%</span>
        <button class="pdf-btn" :title="$t('viewer.zoomIn')" @click="zoom(1.2)"><ZoomIn :size="14" /></button>
        <button class="pdf-btn" :class="{ on: fitWidth }" :title="$t('viewer.fitWidth')" @click="fit"><ScanLine :size="14" /></button>
        <span class="sep" />
      </template>
      <a class="pdf-btn" :href="download ?? src" download :title="$t('common.download')"><Download :size="14" /></a>
      <button class="pdf-btn" :title="$t('viewer.fullscreen')" @click="toggleFullscreen"><Minimize v-if="fullscreen" :size="14" /><Maximize v-else :size="14" /></button>
    </div>
    <div ref="scroller" class="pdf-scroll">
      <div v-if="loading" class="pdf-state"><UiSpinner /></div>
      <div v-else-if="error" class="pdf-state"><FileWarning :size="22" /> <span>{{ $t('viewer.pdfError') }}</span> <a :href="src" target="_blank" rel="noopener">{{ $t('common.open') }}</a></div>
      <div ref="pagesEl" class="pdf-pages">
        <div v-for="n in numPages" :key="n" class="pdf-page" :data-page="n" :style="pageStyle" @dblclick="onDoubleClick($event, n)"><canvas /></div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.pdf { display: flex; flex-direction: column; border-radius: var(--r-md); border: 1px solid var(--border); overflow: hidden; background: var(--bg-column); box-shadow: var(--shadow-card); margin: 1em 0; }
.pdf.fullscreen { border-radius: 0; margin: 0; background: var(--bg); }
.pdf-bar { display: flex; align-items: center; gap: 2px; height: 38px; padding: 0 6px 0 12px; background: var(--bg-card); border-bottom: 1px solid var(--border); flex: none; font-size: var(--fs-sm); }
.pdf-name { font-weight: 600; font-family: var(--font-display); min-width: 0; color: var(--text-2); }
.pdf-btn { width: 28px; height: 28px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-2); }
.pdf-btn:hover:not(:disabled) { background: var(--bg-hover); color: var(--text); }
.pdf-btn:disabled { opacity: 0.35; }
.pdf-btn.on { color: var(--accent-text); }
.pdf-page-n, .pdf-zoom { color: var(--text-2); font-family: var(--font-mono); font-size: var(--fs-xs); min-width: 48px; text-align: center; }
.sep { width: 1px; height: 16px; background: var(--border-strong); margin: 0 4px; }
.pdf-scroll { flex: 1; overflow: auto; position: relative; }
.pdf-pages { display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 16px; min-width: max-content; }
.pdf-page { background: #fff; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3); border-radius: 2px; flex: none; }
.pdf-page canvas { width: 100%; height: 100%; display: block; }
.pdf-state { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; gap: 10px; color: var(--text-2); }
.pdf-state a { color: var(--accent-text); }
.pdf-btn:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); color: var(--text); }
</style>
