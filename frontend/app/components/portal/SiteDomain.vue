<script setup lang="ts">
import { codeOf } from '~/utils/portalNav'

/** Portail à son propre domaine : `/<document>-<clé>`. Le serveur sait lequel, d'après le domaine. */
const route = useRoute()
const item = computed(() => (route.params.item ? codeOf(String(route.params.item)) : null))
</script>

<template>
  <PortalSite base="/api/portals/domain" :item-key="item" />
</template>
