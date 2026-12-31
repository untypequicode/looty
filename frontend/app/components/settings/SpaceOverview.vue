<script setup lang="ts">
import { useWorkspace } from '~/composables/useWorkspace'

/** Usage de l'espace, pour ses administrateurs. */
const { wsId } = useWorkspace()
</script>

<template>
  <AdminInsights :endpoint="`/api/workspaces/${wsId}/admin/analytics`" />
</template>
