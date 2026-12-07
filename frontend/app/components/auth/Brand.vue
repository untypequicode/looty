<script setup lang="ts">
/** Logo fixe + mot « Looty » dans la police d'affichage du thème : en-tête des écrans d'entrée. */
withDefaults(defineProps<{ size?: number }>(), { size: 28 })
</script>

<template>
  <div class="auth-brand">
    <AppLogoMark :size="size" />
    <span class="auth-wordmark">Looty</span>
  </div>
</template>

<style scoped>
.auth-brand { display: flex; align-items: center; gap: 10px; }
.auth-wordmark { font-family: var(--font-display); font-size: 20px; font-weight: 600; letter-spacing: -0.01em; color: var(--text); }
</style>
