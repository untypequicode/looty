<script setup lang="ts">
import { codeOf } from '~/utils/portalNav'

/** Portail en ligne : `/p/<nom>-<code>/<document>-<clé>`. Seuls le code et la clé comptent. */
definePageMeta({ layout: false, keepalive: false })
const route = useRoute()
const code = computed(() => codeOf(String(route.params.address ?? '')))
const item = computed(() => (route.params.item ? codeOf(String(route.params.item)) : null))
</script>

<template>
  <PortalSite :base="`/api/portals/${encodeURIComponent(code)}`" :item-key="item" />
</template>
