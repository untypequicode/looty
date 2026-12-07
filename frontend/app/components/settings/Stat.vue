<script setup lang="ts">
import type { Component } from 'vue'

/** Ligne de chiffre : icône et libellé (et sa précision) à gauche, valeur en mono à droite. Remplace les tuiles de chiffres. */
defineProps<{ icon?: Component; label: string; value: string | number; sub?: string; tone?: 'ok' | 'warn' | 'bad' }>()
</script>

<template>
  <div class="stat" :class="tone">
    <component :is="icon" v-if="icon" :size="15" class="stat-ic" />
    <div class="stat-text">
      <div class="stat-label">{{ label }}</div>
      <div v-if="sub || $slots.default" class="stat-sub">{{ sub }}<slot /></div>
    </div>
    <div class="stat-value">{{ value }}</div>
  </div>
</template>

<style scoped>
.stat { display: flex; align-items: center; gap: 10px; padding: 10px 16px; min-height: 48px; font-size: var(--fs-md); }
.stat + .stat { border-top: 1px solid var(--border); }
.stat-ic { flex: none; color: var(--text-2); }
.stat-text { flex: 1; min-width: 0; }
.stat-label { color: var(--text); font-weight: 500; }
.stat-sub { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; margin-top: 1px; font-size: var(--fs-sm); color: var(--text-2); overflow-wrap: anywhere; }
.stat-sub :deep(a) { color: inherit; display: inline-flex; }
.stat-sub :deep(.warn) { color: var(--orange); }
.stat-sub :deep(.ok) { color: var(--green); }
.stat-sub :deep(.bad) { color: var(--red); }
.stat-value { flex: none; font-family: var(--font-mono); font-size: var(--fs-md); font-variant-numeric: tabular-nums; color: var(--text); text-align: right; }
.stat.warn .stat-ic { color: var(--orange); }
.stat.bad .stat-ic { color: var(--red); }
.stat.ok .stat-ic { color: var(--green); }
</style>
