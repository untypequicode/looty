<script setup lang="ts">
import { useI18n } from '~/composables/useI18n'
import { callState, inCall, joinCall } from '~/composables/useCall'
import { postNative } from '~/composables/useNative'
import { links, useWorkspace } from '~/composables/useWorkspace'
import type { CallKind } from '~/utils/callRtc'

/**
 * Écran d'appel de l'application Android (ADR 0019) : cette page ne contient que l'appel, affiché par CallBar. Elle rejoint
 * la salle en s'ouvrant et rend la main à l'application quand on raccroche.
 */
definePageMeta({ layout: false })
const { t } = useI18n()
const route = useRoute()
const { wsId } = useWorkspace()
const kind = route.params.kind as string
const id = route.params.id as string
const title = typeof route.query.title === 'string' ? route.query.title.slice(0, 200) : t('calls.inCall')

function close() {
  if (!postNative('callClosed')) navigateTo(links.home(wsId.value))
}
let joined = false
watch(inCall, (on) => {
  if (on) joined = true
  // Raccroché : l'écran se ferme. Une erreur reste affichée, avec de quoi réessayer.
  else if (joined && !callState.error) close()
})
const join = () => joinCall(kind as CallKind, id, title, route.fullPath)
onMounted(() => { if (['page', 'project', 'workspace'].includes(kind)) void join(); else close() })
useHead({ title: () => title })
</script>

<template>
  <main class="ca">
    <template v-if="!inCall">
      <h1>{{ title }}</h1>
      <div v-if="callState.error" class="ca-actions">
        <UiButton variant="primary" size="lg" @click="join">{{ t('calls.retry') }}</UiButton>
        <UiButton size="lg" @click="close">{{ t('common.close') }}</UiButton>
      </div>
      <UiSpinner v-else />
    </template>
  </main>
</template>

<style scoped>
.ca { min-height: 100dvh; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 20px; padding: 24px; background: var(--bg); text-align: center; }
.ca h1 { margin: 0; font-family: var(--font-display); font-size: 20px; font-weight: 600; }
.ca-actions { display: flex; gap: 10px; }
</style>
