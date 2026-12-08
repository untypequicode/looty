<script setup lang="ts">
import { highlightCode } from '~/editor/richMarkdown'

/**
 * Bloc de code d'une diapositive : même coloration que les pages (lowlight, chargé à la demande). Le
 * texte est posé par script (pas par le gabarit) pour que la coloration remplace les nœuds sans conflit.
 */
const props = defineProps<{ source: string; language: string; fontSize: number }>()
const code = ref<HTMLElement | null>(null)
function paint() {
  const el = code.value
  if (!el) return
  const lang = /^[\w+#.-]{1,32}$/.test(props.language) ? props.language : 'plaintext'
  el.className = `language-${lang}`
  el.textContent = props.source
  if (lang !== 'plaintext') highlightCode(el)
}
onMounted(paint)
watch(() => [props.source, props.language], paint)
</script>

<template>
  <pre class="sc" :style="{ fontSize: `${fontSize}px` }"><code ref="code" /></pre>
</template>

<style scoped>
.sc { margin: 0; width: 100%; height: 100%; box-sizing: border-box; padding: 0.7em 0.9em; overflow: hidden; background: var(--bg-code); color: var(--text); border: 1px solid var(--border-strong); border-radius: var(--r-sm); font-family: var(--font-mono); line-height: 1.45; white-space: pre; tab-size: 2; }
.sc code { font-family: inherit; background: none; padding: 0; }
</style>
