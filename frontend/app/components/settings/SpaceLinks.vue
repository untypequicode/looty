<script setup lang="ts">
import { useWorkspace } from '~/composables/useWorkspace'

/** Liens publics de l'espace, pour ses administrateurs. */
const { wsId } = useWorkspace()
</script>

<template>
  <SettingsPublicLinks :ws-id="wsId" />
</template>
