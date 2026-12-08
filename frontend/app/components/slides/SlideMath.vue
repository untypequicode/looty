<script setup lang="ts">
import { renderMath } from '~/editor/latex'

/**
 * Formule d'une diapositive : même rendu que les pages (KaTeX et son préambule, chargés à la demande).
 * Une source invalide reste affichée en texte, sans message technique sur la diapositive.
 */
const props = defineProps<{ source: string; fontSize: number; color: string }>()
type Katex = { renderToString: (s: string, o: object) => string }
let lib: Promise<Katex> | null = null
const load = () => (lib ??= Promise.all([import('katex'), import('katex/dist/katex.min.css')]).then(([m]) => (m.default ?? m) as unknown as Katex))
const html = ref('')
const failed = ref(false)
let run = 0
async function render() {
  const n = ++run
  const src = props.source
  if (!src.trim()) { html.value = ''; failed.value = false; return }
  const katex = await load()
  if (n !== run) return
  const r = renderMath(katex, src, undefined, true)
  html.value = r.html
  failed.value = !r.html
}
onMounted(render)
watch(() => props.source, render)
</script>

<template>
  <div class="sm" :style="{ fontSize: `${fontSize}px`, color }">
    <div v-if="html" v-html="html" />
    <code v-else-if="failed" class="sm-src">{{ source }}</code>
  </div>
</template>

<style scoped>
.sm { width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; overflow: hidden; }
.sm :deep(.katex-display) { margin: 0; }
.sm-src { font-family: var(--font-mono); font-size: 0.6em; color: var(--text-2); white-space: pre-wrap; }
</style>
