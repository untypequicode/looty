<script setup lang="ts">
import type { Component } from 'vue'
import { Check, ChevronRight, X } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'

/** Liste courte d'actions à faire une fois, que la personne peut masquer. */
interface Step { id: string; label: string; hint?: string; icon: Component; done: boolean; run: () => void }
const props = defineProps<{ title: string; hint?: string; hideLabel: string; steps: Step[] }>()
defineEmits<{ hide: [] }>()
const { t } = useI18n()
const done = computed(() => props.steps.filter((s) => s.done).length)
</script>

<template>
  <section class="stc" :aria-label="title">
    <header class="stc-head">
      <div class="stc-text">
        <h2>{{ title }}</h2>
        <p v-if="hint">{{ hint }}</p>
      </div>
      <span class="stc-count">{{ t('welcome.progress', { done, total: steps.length }) }}</span>
      <UiTooltip :text="hideLabel"><UiButton size="sm" variant="ghost" :icon="X" :aria-label="hideLabel" @click="$emit('hide')" /></UiTooltip>
    </header>
    <div class="stc-list">
      <button v-for="s in steps" :key="s.id" class="stc-step" :class="{ done: s.done }" :data-step="s.id" @click="s.run()">
        <span class="stc-mark"><Check v-if="s.done" :size="13" /><component :is="s.icon" v-else :size="15" /></span>
        <span class="stc-label"><b>{{ s.label }}</b><small v-if="s.hint">{{ s.hint }}</small></span>
        <span v-if="s.done" class="sr-only">{{ t('adminSetup.done') }}</span>
        <ChevronRight :size="14" class="stc-go" />
      </button>
    </div>
  </section>
</template>

<style scoped>
.stc { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card); overflow: hidden; }
.stc-head { display: flex; align-items: center; gap: 10px; padding: 12px 10px 12px 16px; }
.stc-text { flex: 1; min-width: 0; }
.stc-head h2 { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; color: var(--text); }
.stc-head p { margin: 2px 0 0; color: var(--text-2); font-size: var(--fs-sm); }
.stc-count { flex: none; color: var(--text-2); font-size: var(--fs-sm); font-variant-numeric: tabular-nums; }
.stc-list { display: grid; grid-template-columns: repeat(auto-fit, minmax(230px, 1fr)); border-top: 1px solid var(--border); }
.stc-step { display: flex; align-items: center; gap: 10px; min-height: 48px; margin: 0 -1px -1px 0; padding: 8px 16px; border: solid var(--border); border-width: 0 1px 1px 0; color: var(--text); text-align: left; }
.stc-step:hover { background: var(--bg-hover); }
.stc-step:focus-visible { outline: 2px solid var(--border-focus); outline-offset: -2px; }
.stc-mark { flex: none; width: 26px; height: 26px; display: grid; place-items: center; border-radius: 50%; background: var(--accent-soft); color: var(--accent-text); }
.stc-label { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; font-size: var(--fs-md); }
.stc-label b { font-weight: 500; }
.stc-label small { color: var(--text-2); font-size: var(--fs-sm); line-height: 1.4; }
.stc-step.done b { color: var(--text-2); text-decoration: line-through; }
.stc-step.done .stc-mark { background: transparent; box-shadow: inset 0 0 0 1px var(--border-strong); color: var(--text-2); }
.stc-go { flex: none; color: var(--text-3); }
</style>
