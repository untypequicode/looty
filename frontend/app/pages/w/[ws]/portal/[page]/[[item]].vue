<script setup lang="ts">
import { PencilLine } from 'lucide-vue-next'
import { codeOf } from '~/utils/portalNav'
import { links } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'

/** Aperçu d'un portail en préparation, dans l'interface du visiteur, pour qui le compose. */
definePageMeta({ layout: false, keepalive: false })
const route = useRoute()
const { t } = useI18n()
const ws = computed(() => String(route.params.ws))
const id = computed(() => String(route.params.page))
const item = computed(() => (route.params.item ? codeOf(String(route.params.item)) : null))
</script>

<template>
  <PortalSite :base="`/api/workspaces/${ws}/portals/${id}/draft`" :item-key="item">
    <template #banner>
      <div class="pv-banner">
        <p>{{ t('portal.draftBanner') }}</p>
        <UiButton size="sm" :icon="PencilLine" :to="links.doc(ws, id)">{{ t('portal.backToCompose') }}</UiButton>
      </div>
    </template>
  </PortalSite>
</template>

<style scoped>
.pv-banner { flex: none; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; padding: 8px 16px; background: var(--accent-soft); border-bottom: 1px solid var(--border); color: var(--text); }
.pv-banner p { flex: 1; min-width: 200px; margin: 0; }
</style>
