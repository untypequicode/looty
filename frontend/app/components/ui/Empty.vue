<script setup lang="ts">
import type { Component } from 'vue'
defineProps<{ icon?: Component; title: string; description?: string }>()
</script>

<template>
  <div class="empty">
    <div v-if="icon" class="empty-icon"><component :is="icon" :size="22" :stroke-width="1.6" /></div>
    <h3 class="empty-title">{{ title }}</h3>
    <p v-if="description" class="empty-desc">{{ description }}</p>
    <div v-if="$slots.default" class="empty-actions"><slot /></div>
  </div>
</template>

<style scoped>
.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  padding: 56px 24px;
  max-width: 380px;
  margin: 0 auto;
}
.empty-icon {
  width: 44px;
  height: 44px;
  display: grid;
  place-items: center;
  border-radius: var(--r-md);
  background: var(--bg-card);
  color: var(--text-2);
  margin-bottom: 14px;
  box-shadow: var(--shadow-card);
}
/* État vide dessiné : une phrase courte puis l'action. Classes stables : .empty,
   .empty-icon, .empty-title, .empty-desc, .empty-actions. */
.empty-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--fs-xl);
  font-weight: 600;
  line-height: 1.3;
  letter-spacing: -0.01em;
  text-wrap: balance;
}
.empty-desc { margin: 6px 0 0; color: var(--text-2); line-height: 1.55; text-wrap: pretty; }
.empty-actions { margin-top: 16px; display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; }
</style>
