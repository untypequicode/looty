<script setup lang="ts">
import { Check, Circle } from 'lucide-vue-next'
import type { StudySet } from '~/composables/useStudy'
import { useI18n } from '~/composables/useI18n'

/**
 * Synthèse : lecture des sections (titre = recto de l'élément, contenu Markdown = verso), avec sommaire.
 * « Lu » est un repère personnel gardé dans ce navigateur : rien n'est envoyé au serveur.
 */
const props = defineProps<{ set: StudySet }>()
const { t } = useI18n()

const key = computed(() => `looty.study.read.${props.set.id}`)
const read = ref<Set<string>>(new Set())
onMounted(() => {
  try { read.value = new Set(JSON.parse(localStorage.getItem(key.value) ?? '[]')) } catch { read.value = new Set() }
})
function toggle(id: string) {
  const next = new Set(read.value)
  if (!next.delete(id)) next.add(id)
  read.value = next
  try { localStorage.setItem(key.value, JSON.stringify([...next])) } catch { /* stockage indisponible : repère non gardé */ }
}

/** Titre du sommaire en texte brut : liens et mise en forme retirés (pas de lien dans un lien). */
const plain = (md: string) => md.replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/[*_`~$\\]/g, "").trim()
const sections = computed(() => props.set.items.map((it, i) => ({ id: it.id ?? String(i), anchor: `sum-${i + 1}`, title: it.prompt, toc: plain(it.prompt), body: it.answer?.back ?? '' })))
const done = computed(() => sections.value.filter((s) => read.value.has(s.id)).length)
</script>

<template>
  <div class="sm">
    <p v-if="!sections.length" class="faint">{{ t('study.noItems') }}</p>
    <template v-else>
      <nav class="sm-toc" :aria-label="t('study.summaryToc')">
        <b>{{ t('study.summaryToc') }}</b>
        <ol>
          <li v-for="s in sections" :key="s.id"><a :href="`#${s.anchor}`" :class="{ done: read.has(s.id) }">{{ s.toc }}</a></li>
        </ol>
        <div class="sm-bar" role="progressbar" aria-valuemin="0" :aria-valuemax="sections.length" :aria-valuenow="done"><i :style="{ width: `${(done / sections.length) * 100}%` }" /></div>
        <small>{{ t('study.summaryProgress', { done, total: sections.length }) }}</small>
      </nav>
      <section v-for="s in sections" :id="s.anchor" :key="s.id" class="sm-sec" :class="{ read: read.has(s.id) }">
        <h2><RichMarkdown :src="s.title" mode="inline" /></h2>
        <RichMarkdown :src="s.body" />
        <UiButton size="xs" variant="ghost" :icon="read.has(s.id) ? Check : Circle" :aria-pressed="read.has(s.id)" @click="toggle(s.id)">{{ read.has(s.id) ? t('study.summaryRead') : t('study.summaryMarkRead') }}</UiButton>
      </section>
    </template>
  </div>
</template>

<style scoped>
.sm { display: flex; flex-direction: column; gap: 16px; max-width: 760px; margin-inline: auto; width: 100%; }
.sm-toc { display: flex; flex-direction: column; gap: 6px; padding: 16px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); box-shadow: var(--shadow-card); }
.sm-toc b { font-family: var(--font-display); font-size: 16px; font-weight: 600; }
.sm-toc ol { margin: 0; padding-left: 20px; }
.sm-toc li { padding: 2px 0; }
.sm-toc a { color: var(--text); text-decoration: none; }
.sm-toc a:hover { text-decoration: underline; }
.sm-toc a:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: var(--r-sm); }
.sm-toc a.done { color: var(--text-2); }
.sm-toc small { font-family: var(--font-mono); color: var(--text-2); }
.sm-bar { height: 4px; border-radius: var(--r-full); background: var(--bg-active); overflow: hidden; }
.sm-bar i { display: block; height: 100%; background: var(--accent); transition: width var(--dur-fast) var(--ease); }
.sm-sec { display: flex; flex-direction: column; gap: 10px; padding: 20px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); box-shadow: var(--shadow-card); scroll-margin-top: 16px; }
.sm-sec.read { background: var(--bg); box-shadow: none; }
.sm-sec h2 { margin: 0; font-family: var(--font-display); font-size: 20px; font-weight: 600; }
.sm-sec > :last-child { align-self: flex-start; }
@media (prefers-reduced-motion: reduce) { .sm-bar i { transition: none; } }
</style>
