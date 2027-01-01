<script setup lang="ts">
import 'katex/dist/katex.min.css'
import { renderChatMarkdown } from '~/editor/chatMarkdown'
import { enhanceRich } from '~/editor/richMarkdown'
import { diagramStyleSettings, resolveStyle } from '~/editor/diagramStyles'
import { useTheme } from '~/composables/useTheme'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'

/**
 * Markdown riche en lecture : formules LaTeX, diagrammes Mermaid et D2, graphes `looty-graph`,
 * encadrés `:::info`, tâches, tableaux, code coloré. `inline` : sans bloc englobant (choix de
 * réponse) ; `auto` : en ligne tant que le texte tient sur une ligne (énoncé court).
 */
defineOptions({ inheritAttrs: false })
const props = withDefaults(defineProps<{ src: string; mode?: 'block' | 'inline' | 'auto' }>(), { mode: 'block' })
const { t } = useI18n()
const { mode: theme } = useTheme()

const inline = computed(() => props.mode === 'inline' || (props.mode === 'auto' && !props.src.includes('\n')))
const html = computed(() => renderChatMarkdown(props.src ?? '', { inline: inline.value }))
const root = ref<HTMLElement | null>(null)
// Changer de thème ou de style de diagramme reconstruit le contenu (les diagrammes se redessinent).
const epoch = ref(0)
const isDark = () => document.documentElement.classList.contains('dark') || !document.documentElement.classList.contains('light')

function run() {
  if (!root.value) return
  enhanceRich(root.value, { dark: isDark(), style: resolveStyle(null, diagramStyleSettings.value), errorLabel: t('rich.diagramError'), tooLargeLabel: t('rich.graphTooLarge') })
}
onMounted(run)
watch(html, () => nextTick(run), { flush: 'post' })
watch([theme, diagramStyleSettings], () => { epoch.value++; nextTick(run) })

// Un graphe est une image : un clic (ou Entrée) l'agrandit dans une fenêtre, avec sa source à copier.
const zoom = ref<{ src: string; source: string } | null>(null)
const zoomOpen = computed({ get: () => !!zoom.value, set: (v) => { if (!v) zoom.value = null } })
function onZoom(e: Event) {
  const img = (e.target as HTMLElement | null)?.closest?.('img.rich-zoom') as HTMLImageElement | null
  if (!img) return
  if (e instanceof KeyboardEvent && e.key !== 'Enter' && e.key !== ' ') return
  e.preventDefault()
  zoom.value = { src: img.src, source: (img.closest('.rich-render') as HTMLElement | null)?.dataset.graphSource ?? '' }
}
async function copySource() {
  try { await navigator.clipboard.writeText(zoom.value?.source ?? ''); toast.success(t('rich.sourceCopied')) } catch { /* presse-papiers refusé */ }
}
</script>

<template>
  <!-- eslint-disable vue/no-v-html : Markdown nettoyé par DOMPurify -->
  <span v-if="inline" v-bind="$attrs" :key="epoch" ref="root" class="rich rich-inline" @click="onZoom" @keydown="onZoom" v-html="html" />
  <div v-else v-bind="$attrs" :key="epoch" ref="root" class="rich" @click="onZoom" @keydown="onZoom" v-html="html" />
  <UiDialog v-model:open="zoomOpen" :title="t('rich.graphTitle')" :width="960">
    <div v-if="zoom" class="rich-zoomed"><img :src="zoom.src" :alt="t('rich.graphTitle')"></div>
    <template #footer>
      <UiButton variant="ghost" @click="copySource">{{ t('rich.copySource') }}</UiButton>
      <UiButton variant="primary" @click="zoomOpen = false">{{ t('common.close') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.rich { min-width: 0; overflow-wrap: anywhere; line-height: 1.55; }
.rich > :deep(:first-child) { margin-top: 0; }
.rich > :deep(:last-child) { margin-bottom: 0; }
.rich :deep(p) { margin: 0 0 8px; }
.rich :deep(ul), .rich :deep(ol) { margin: 0 0 8px; padding-left: 22px; }
.rich :deep(h1), .rich :deep(h2), .rich :deep(h3), .rich :deep(h4), .rich :deep(h5), .rich :deep(h6) { margin: 10px 0 4px; font-size: 1.05em; font-family: var(--font-display); font-weight: 600; }
.rich :deep(a) { color: var(--accent-text); }
.rich :deep(a:focus-visible) { outline: none; box-shadow: 0 0 0 2px var(--border-focus); border-radius: 2px; }
.rich :deep(pre) { overflow-x: auto; margin: 0 0 8px; padding: 8px 10px; border-radius: var(--r-sm); background: var(--bg-code, var(--bg-elevated)); font-size: var(--fs-xs); }
.rich :deep(code) { font-family: var(--font-mono); font-size: 0.92em; }
.rich :deep(:not(pre) > code) { padding: 0 4px; border-radius: 3px; background: var(--bg-code, var(--bg-hover)); }
.rich :deep(table) { display: block; max-width: 100%; overflow-x: auto; border-collapse: collapse; margin: 0 0 8px; font-size: var(--fs-sm); }
.rich :deep(th), .rich :deep(td) { border: 1px solid var(--border); padding: 4px 10px; }
.rich :deep(th) { background: var(--bg-hover); text-align: left; }
.rich :deep(blockquote) { margin: 0 0 8px; padding: 2px 0 2px 12px; border-left: 2px solid var(--border-strong); color: var(--text-2); }
.rich :deep(.katex-display) { overflow-x: auto; overflow-y: hidden; margin: 6px 0; }
.rich :deep(.callout) { margin: 0 0 8px; padding: 8px 12px; border-radius: var(--r-md); border: 1px solid color-mix(in srgb, var(--c-line, var(--border-strong)) 28%, transparent); background: var(--c-bg); }
.rich :deep(.callout > :last-child) { margin-bottom: 0; }
.rich :deep(.callout-info) { --c-bg: color-mix(in srgb, var(--blue) 10%, transparent); --c-line: var(--blue); }
.rich :deep(.callout-success) { --c-bg: color-mix(in srgb, var(--green) 12%, transparent); --c-line: var(--green); }
.rich :deep(.callout-warning) { --c-bg: color-mix(in srgb, var(--orange) 13%, transparent); --c-line: var(--orange); }
.rich :deep(.callout-tip) { --c-bg: color-mix(in srgb, var(--accent) 10%, transparent); --c-line: var(--accent); }
.rich :deep(.rich-check) { display: inline-block; vertical-align: -2px; width: 14px; height: 14px; margin-right: 4px; border: 1.5px solid var(--border-strong, var(--text-3)); border-radius: 3px; position: relative; }
.rich :deep(.rich-check[aria-checked='true']) { background: var(--accent); border-color: var(--accent); }
.rich :deep(.rich-check[aria-checked='true'])::after { content: ''; position: absolute; left: 3.5px; top: 0.5px; width: 4px; height: 8px; border: solid var(--accent-text); border-width: 0 2px 2px 0; transform: rotate(45deg); }
.rich :deep(li:has(> .rich-check)) { list-style: none; margin-left: -22px; }
.rich :deep(.rich-diagram) { margin: 0 0 8px; }
.rich :deep(.rich-render) { display: flex; justify-content: center; overflow-x: auto; padding: 10px; border-radius: var(--r-md); }
.rich :deep(.rich-render svg) { max-width: 100%; height: auto; }
.rich :deep(.rich-render img) { max-width: 100%; max-height: 420px; }
.rich :deep(img.rich-zoom) { cursor: zoom-in; }
.rich :deep(.rich-err) { display: block; margin-top: 4px; color: var(--red); font-size: var(--fs-xs); }
.rich-zoomed { display: flex; justify-content: center; overflow: auto; max-height: 70vh; }
.rich-zoomed img { max-width: 100%; height: auto; }
</style>
