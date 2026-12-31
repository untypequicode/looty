<script setup lang="ts">
import { useI18n } from '~/composables/useI18n'

/** Comment sortir ses données de l'outil d'origine, et ce que l'import en garde. */
const { t } = useI18n()
const TOOLS = [
  { id: 'notion', label: 'Notion', steps: 3 },
  { id: 'obsidian', label: 'Obsidian', steps: 2 },
  { id: 'trello', label: 'Trello', steps: 2 },
  { id: 'outline', label: 'Outline', steps: 2 },
  { id: 'others', label: '', steps: 2 },
]
const tool = ref('')
const current = computed(() => TOOLS.find((x) => x.id === tool.value))
</script>

<template>
  <div class="ih">
    <span id="ih-from" class="ih-label">{{ t('importHelp.from') }}</span>
    <div class="ih-tools" role="group" aria-labelledby="ih-from">
      <button v-for="x in TOOLS" :key="x.id" type="button" class="ih-tool" :class="{ on: tool === x.id }" :aria-pressed="tool === x.id" @click="tool = tool === x.id ? '' : x.id">{{ x.label || t('importHelp.other') }}</button>
    </div>
    <div v-if="current" class="ih-body" aria-live="polite">
      <ol><li v-for="n in current.steps" :key="n">{{ t(`importHelp.${tool}.s${n}`) }}</li></ol>
      <b>{{ t('importHelp.becomes') }}</b>
      <ul><li v-for="n in 2" :key="n">{{ t(`importHelp.${tool}.l${n}`) }}</li></ul>
    </div>
  </div>
</template>

<style scoped>
.ih { display: flex; flex-direction: column; gap: 8px; }
.ih-label { color: var(--text-2); font-size: var(--fs-sm); font-weight: 500; }
.ih-tools { display: flex; flex-wrap: wrap; gap: 6px; }
.ih-tool { height: 28px; padding: 0 12px; border: 1px solid var(--border-strong); border-radius: var(--r-full); background: var(--bg-card); color: var(--text); font-size: var(--fs-sm); font-weight: 500; }
.ih-tool:hover { background: var(--bg-hover); }
.ih-tool:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.ih-tool.on { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-text); }
.ih-body { padding: 12px 14px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); color: var(--text); font-size: var(--fs-sm); line-height: 1.5; }
.ih-body ol, .ih-body ul { margin: 0; padding-left: 18px; display: grid; gap: 4px; }
.ih-body ol { list-style: decimal; }
.ih-body ul { list-style: disc; }
.ih-body b { display: block; margin: 10px 0 4px; font-weight: 600; }
@media (pointer: coarse) { .ih-tool { height: 38px; } }
</style>
