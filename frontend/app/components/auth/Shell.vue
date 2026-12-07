<script setup lang="ts">
/**
 * Cadre des écrans d'entrée : fond du thème, carte calme centrée, marque (logo fixe + « Looty » en
 * police d'affichage) puis le contenu. Classes stables : .entry, .entry-card, .entry-brand,
 * .entry-title, .entry-sub.
 */
withDefaults(defineProps<{ width?: number; top?: boolean; brand?: boolean }>(), { width: 400, top: false, brand: true })
</script>

<template>
  <main class="entry" :class="{ 'entry-top': top }">
    <div class="entry-card" :style="{ maxWidth: `${width}px` }">
      <AuthBrand v-if="brand" class="entry-brand" />
      <slot />
    </div>
  </main>
</template>

<style scoped>
.entry { min-height: calc(100dvh - var(--demo-banner-h, 0px)); display: grid; place-items: center; padding: 24px; background: var(--bg); }
.entry-top { place-items: start center; padding-top: 48px; }
.entry-card {
  width: 100%; display: flex; flex-direction: column; gap: 0;
  background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card);
  padding: 32px 28px;
}
.entry-brand { justify-content: center; margin-bottom: 24px; }
.entry-card :deep(.entry-title) { margin: 0; text-align: center; font-family: var(--font-display); font-size: var(--fs-xl); font-weight: 600; letter-spacing: -0.02em; line-height: 1.2; text-wrap: balance; color: var(--text); }
.entry-card :deep(.entry-sub) { margin: 8px 0 24px; text-align: center; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
@media (max-width: 640px) { .entry { padding: 16px; } .entry-card { padding: 24px 20px; } }
</style>
