<script setup lang="ts">
import { useCreateActions, type CreateAction } from '~/composables/useCreateActions'

/** Écran vide : l'action qui le remplit, si le rôle la permet (même en lecture : créer passe en édition). */
const props = defineProps<{ action: CreateAction['id']; size?: 'sm' | 'md' }>()
const actions = useCreateActions()
const found = computed(() => actions.value.find((a) => a.id === props.action))
</script>

<template>
  <UiButton v-if="found" :size="size" :variant="size === 'sm' ? 'secondary' : 'primary'" :icon="found.icon" @click="found.run()">{{ found.label }}</UiButton>
</template>
