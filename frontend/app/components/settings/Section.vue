<script setup lang="ts">
defineProps<{ title?: string; description?: string; danger?: boolean }>()
</script>

<template>
  <section class="ss" :class="{ danger }">
    <header v-if="title || description || $slots.actions" class="ss-head">
      <div>
        <h2 v-if="title" class="ss-title">{{ title }}</h2>
        <p v-if="description">{{ description }}</p>
      </div>
      <div class="ss-actions"><slot name="actions" /></div>
    </header>
    <div class="ss-card"><slot /></div>
  </section>
</template>

<style scoped>
.ss + .ss { margin-top: 28px; }
.ss-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; margin-bottom: 10px; }
.ss-head h2 { margin: 0; font-family: var(--font-display); font-size: 16px; font-weight: 600; letter-spacing: -0.01em; }
.ss-head p { margin: 4px 0 0; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
.ss-actions { display: flex; gap: 8px; flex: none; }
.ss-card { border-radius: var(--r-md); background: var(--bg-card); border: 1px solid var(--border); box-shadow: var(--shadow-card); overflow: hidden; }
.ss.danger .ss-card { border-color: color-mix(in srgb, var(--red) 40%, var(--border)); }
</style>
