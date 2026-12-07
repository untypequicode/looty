<script setup lang="ts">
import { motion } from '~/composables/useMotion'
import { useAppearance, usePublicSettings } from '~/composables/useAppearance'
import { isPane } from '~/composables/usePane'

const { data: settings } = usePublicSettings()
// Thème et couleur d'accent de l'espace ouvert (personne › espace › instance).
useAppearance()

useHead(() => ({
  titleTemplate: (chunk?: string) => {
    const name = settings.value?.app_name || 'Looty'
    return chunk ? `${chunk} · ${name}` : name
  },
  // Favicon de l’instance (réglage admin), sinon l’astérisque de Looty.
  link: [settings.value?.favicon_url ? { rel: 'icon', href: settings.value.favicon_url } : { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' }],
  script:
    settings.value?.umami_website_id && settings.value?.umami_script_url
      ? [{ src: settings.value.umami_script_url, 'data-website-id': settings.value.umami_website_id, defer: true }]
      : [],
}))

const pageTransition = { css: false, mode: 'out-in' as const, onEnter: motion.page.onEnter, onLeave: motion.page.onLeave }
</script>

<template>
  <!-- Le volet de droite (écran partagé) n'affiche que la page : le bandeau reste dans la fenêtre principale. -->
  <AppDemoBanner v-if="!isPane" />
  <NuxtLayout>
    <!-- Pages gardées en mémoire : chaque onglet retrouve sa page telle quelle (défilement, éditeur). -->
    <NuxtPage :transition="pageTransition" :keepalive="{ max: 10 }" :page-key="(r) => r.path" />
  </NuxtLayout>
  <AppCallBar />
  <UiToaster />
  <UiConfirmHost />
</template>
