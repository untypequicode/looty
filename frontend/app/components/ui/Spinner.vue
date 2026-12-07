<script setup lang="ts">
withDefaults(defineProps<{ size?: number }>(), { size: 16 })
</script>

<template>
  <span class="spinner" :style="{ width: `${size}px`, height: `${size}px` }" role="status" :aria-label="$t('common.loading')" />
</template>

<style scoped>
/* Forme seule : chaque thème dessine son indicateur et son mouvement dans loading.css
   (classe stable .spinner) ; sans règle, c'est l'anneau qui tourne (Graphite). */
.spinner {
  display: inline-block;
  flex: none;
  box-sizing: border-box;
  border-radius: 50%;
  border: 2px solid var(--border-strong);
  border-top-color: var(--accent);
  animation: spin 0.7s linear infinite;
}
</style>
