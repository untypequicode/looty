<script setup lang="ts">
import type { Component } from 'vue'
import { useSettingAnchor } from '~/composables/useSettingAnchor'

/** Section de réglages : une carte calme, son en-tête (icône, titre, texte, actions) puis des lignes séparées d'un filet. */
const props = defineProps<{ title?: string; description?: string; danger?: boolean; icon?: Component; anchor?: string }>()
const { el, found, scope } = useSettingAnchor(() => props.anchor)
</script>

<template>
  <section :id="anchor" ref="el" class="ss" :class="{ danger, found }">
    <div class="ss-card">
      <header v-if="title || description || $slots.actions" class="ss-head">
        <component :is="icon" v-if="icon" :size="16" class="ss-icon" />
        <div class="ss-text">
          <h2 v-if="title" class="ss-title">{{ title }} <span v-if="scope" class="set-scope">{{ scope }}</span></h2>
          <p v-if="description" class="ss-desc">{{ description }}</p>
        </div>
        <div v-if="$slots.actions" class="ss-actions"><slot name="actions" /></div>
      </header>
      <div class="ss-body"><slot /></div>
    </div>
  </section>
</template>

<style scoped>
.ss + .ss { margin-top: 20px; }
.ss-card { border-radius: var(--r-md); background: var(--bg-card); border: 1px solid var(--border); box-shadow: var(--shadow-card); overflow: hidden; }
.ss.found .ss-card { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
.ss-head { display: flex; align-items: flex-start; gap: 10px; padding: 14px 16px 12px; }
.ss-icon { flex: none; margin-top: 2px; color: var(--text-2); }
.ss-text { flex: 1; min-width: 0; }
.ss-title { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; line-height: 1.3; letter-spacing: -0.01em; color: var(--text); }
.ss-desc { margin: 3px 0 0; max-width: 68ch; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
.ss-actions { display: flex; align-items: center; gap: 8px; flex: none; }
.ss-head + .ss-body:not(:empty) { border-top: 1px solid var(--border); }
.ss.danger .ss-card { border-color: color-mix(in srgb, var(--red) 45%, var(--border)); }
.ss.danger .ss-icon { color: var(--red); }
@media (max-width: 639px) {
  .ss-head { flex-wrap: wrap; }
  .ss-actions { width: 100%; }
}
</style>

<style>
/* Portée d'un réglage, quand elle diffère de celle de la page. */
.set-scope { display: inline-block; margin-left: 4px; padding: 0 7px; border: 1px solid var(--border); border-radius: var(--r-full); color: var(--text-2); font-family: var(--font); font-size: var(--fs-xs); font-weight: 500; line-height: 18px; letter-spacing: 0; vertical-align: middle; white-space: nowrap; }
/* Déclencheur de liste déroulante commun aux réglages (bouton d'un UiCombobox ou <select> natif). */
.set-select {
  position: relative;
  display: block;
  max-width: 100%;
  height: 30px;
  padding: 0 30px 0 10px;
  border-radius: var(--r-sm);
  border: 1px solid var(--border-strong);
  background: var(--bg-input);
  color: var(--text);
  font: inherit;
  font-size: var(--fs-sm);
  line-height: 28px;
  text-align: left;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  cursor: pointer;
  transition: border-color var(--dur-fast) var(--ease), box-shadow var(--dur-fast) var(--ease);
}
button.set-select::after {
  content: '';
  position: absolute;
  top: 50%;
  right: 9px;
  width: 13px;
  height: 13px;
  margin-top: -6.5px;
  background: var(--text-2);
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E") center / contain no-repeat;
}
select.set-select { padding-right: 8px; }
.set-select:hover { border-color: var(--text-3); }
.set-select:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.set-select:disabled { opacity: 0.5; cursor: default; }
</style>
