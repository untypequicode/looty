<script setup lang="ts" generic="T extends string">
import type { Component } from 'vue'

const model = defineModel<T>({ required: true })
defineProps<{ options: { value: T; label?: string; icon?: Component; title?: string; disabled?: boolean }[]; size?: 'sm' | 'md' }>()
</script>

<template>
  <div class="seg" :class="size ?? 'sm'" role="tablist">
    <button
      v-for="o in options"
      :key="o.value"
      role="tab"
      class="seg-btn"
      :class="{ active: model === o.value }"
      :aria-selected="model === o.value"
      :disabled="o.disabled"
      :title="o.title ?? o.label"
      @click="!o.disabled && (model = o.value)"
    >
      <component :is="o.icon" v-if="o.icon" :size="14" />
      <span v-if="o.label">{{ o.label }}</span>
    </button>
  </div>
</template>

<style scoped>
.seg {
  display: inline-flex;
  padding: 3px;
  gap: 2px;
  background: var(--bg-hover);
  border-radius: var(--r-md);
}
.seg-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 24px;
  padding: 0 10px;
  border-radius: calc(var(--r-md) - 2px);
  color: var(--text-2);
  font-size: var(--fs-sm);
  font-weight: 500;
  transition: background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease);
}
.seg.md .seg-btn { height: 26px; padding: 0 10px; }
.seg-btn:hover { color: var(--text); }
.seg-btn.active { background: var(--bg-elevated); color: var(--text); box-shadow: var(--shadow-sm); }
</style>
