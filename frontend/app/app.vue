<script setup lang="ts">
import { motion } from '~/composables/useMotion'
import { useAppearance, usePublicSettings } from '~/composables/useAppearance'
import { isPane } from '~/composables/usePane'
import { callBarWanted } from '~/composables/callFlag'
import { codeOf } from '~/utils/portalNav'
import { onPortalDomain } from '~/utils/portalDomain'

const { data: settings } = usePublicSettings()
// Thème et couleur d'accent de l'espace ouvert (personne › espace › instance).
useAppearance()

// L'adresse d'un portail contient son code secret : jamais envoyée à la mesure d'audience.
const route = useRoute()
const inPortal = computed(() => onPortalDomain || route.path.startsWith('/p/') || (typeof location !== 'undefined' && location.pathname.startsWith('/p/')))

useHead(() => ({
  titleTemplate: (chunk?: string) => {
    const name = settings.value?.app_name || 'Looty'
    return chunk ? `${chunk} · ${name}` : name
  },
  // Favicon de l’instance (réglage admin), sinon l’astérisque de Looty.
  link: [settings.value?.favicon_url ? { rel: 'icon', href: settings.value.favicon_url } : { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' }],
  script:
    !inPortal.value && settings.value?.umami_website_id && settings.value?.umami_script_url
      ? [{ src: settings.value.umami_script_url, 'data-website-id': settings.value.umami_website_id, defer: true }]
      : [],
}))

/** Un portail garde son menu d'un document à l'autre : une seule clé pour toutes ses adresses. */
const pageKey = (r: { path: string; params: Record<string, unknown> }) => {
  if (onPortalDomain) return 'portal-domain'
  if (r.path.startsWith('/p/')) return `portal-${codeOf(String(r.params.address))}`
  return /^\/w\/[^/]+\/portal\//.test(r.path) ? r.path.split('/').slice(0, 5).join('/') : r.path
}
const pageTransition = { css: false, mode: 'out-in' as const, onEnter: motion.page.onEnter, onLeave: motion.page.onLeave }
</script>

<template>
  <!-- Le volet de droite (écran partagé) n'affiche que la page : le bandeau reste dans la fenêtre principale. -->
  <AppDemoBanner v-if="!isPane && !onPortalDomain" />
  <NuxtLayout>
    <!-- Pages gardées en mémoire : chaque onglet retrouve sa page telle quelle (défilement, éditeur). -->
    <NuxtPage :transition="pageTransition" :keepalive="{ max: 10 }" :page-key="pageKey" />
  </NuxtLayout>
  <LazyAppCallBar v-if="callBarWanted" />
  <UiToaster />
  <UiConfirmHost />
</template>
