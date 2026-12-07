<script setup lang="ts">
// Texte découpé en caractères (un <span class="flap-ch"> chacun). Sans style de thème, il se lit comme du texte simple ;
// le thème Départs en fait des palettes à ligne médiane (split-flap).
defineProps<{ text: string }>()
</script>

<template>
  <span class="flap"><span v-for="(c, i) in [...text]" :key="i" class="flap-ch" :style="{ '--i': i }">{{ c === ' ' ? ' ' : c }}</span></span>
</template>
