<script setup lang="ts">
/**
 * Logo de Looty : astérisque à cinq branches sur un pavé indigo. Fixe, il ne suit jamais le
 * thème (voir DESIGN.md) ; seul le mot « Looty » à côté prend la police du thème.
 */
withDefaults(defineProps<{ size?: number }>(), { size: 22 })
const BRANCHES = [0, 72, 144, 216, 288]
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 512 512" class="logo-mark" role="img" aria-label="Looty">
    <rect width="512" height="512" rx="116" fill="#4B4FE3" />
    <line
      v-for="(a, i) in BRANCHES" :key="a" x1="256" y1="262" x2="256" y2="126"
      :stroke="i ? '#FFFFFF' : '#C9CCFF'" stroke-width="58" stroke-linecap="round" :transform="`rotate(${a} 256 262)`"
    />
  </svg>
</template>

<style scoped>
.logo-mark { flex: none; display: block; }
</style>
