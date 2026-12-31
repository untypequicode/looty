<script setup lang="ts">
import { Cloud, KeyRound, Link2Off, Plus } from 'lucide-vue-next'
import { useQueryClient } from '@tanstack/vue-query'
import { disconnectStorage, storageKey, useStorages, type StorageAccount } from '~/composables/useExternalStorage'
import { confirmDialog } from '~/composables/useConfirm'
import { useAuth } from '~/composables/useAuth'
import { useDemo } from '~/composables/useDemo'
import { useI18n } from '~/composables/useI18n'
import { links, useWorkspace } from '~/composables/useWorkspace'

const { t } = useI18n()
const qc = useQueryClient()
const { isDemo, settingsLoaded } = useDemo()
const { data: storages } = useStorages(() => settingsLoaded.value && !isDemo.value)
const { user } = useAuth()
const { wsId } = useWorkspace()
const connecting = ref(false)
const account = ref<StorageAccount>()
function connect(a?: StorageAccount) {
  account.value = a
  connecting.value = true
}

async function disconnect(a: StorageAccount) {
  if (!(await confirmDialog({ title: t('extStorage.disconnectTitle', { name: a.name }), message: t('extStorage.disconnectMessage'), confirmLabel: t('extStorage.disconnect'), danger: true }))) return
  await disconnectStorage(a.id)
  qc.invalidateQueries({ queryKey: storageKey })
}
</script>

<template>
  <SettingsSection :title="t('extStorage.title')" :icon="Cloud" :description="t('extStorage.description')">
    <template #actions><UiButton size="sm" :icon="Plus" @click="connect()">{{ t('extStorage.connect') }}</UiButton></template>
    <SettingsRow v-for="a in storages?.accounts ?? []" :key="a.id" :label="a.name" :hint="`${a.kind === 'other' ? 'WebDAV' : t(`extStorage.services.${a.kind}`)} · ${a.username}`">
      <UiButton size="sm" variant="ghost" :icon="KeyRound" @click="connect(a)">{{ t('extStorage.reconnect') }}</UiButton>
      <UiButton size="sm" variant="ghost" :icon="Link2Off" @click="disconnect(a)">{{ t('extStorage.disconnect') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="storages?.google" label="Google Drive" :hint="t('extStorage.googleRow')" />
    <SettingsRow v-else-if="storages && user?.is_super_admin" label="Google Drive" :hint="t('extStorage.googleOffRow')">
      <NuxtLink :to="links.settings(wsId, 'google-drive')" class="es-link">{{ t('extStorage.googleSetUp') }}</NuxtLink>
    </SettingsRow>
    <StorageConnectDialog v-model:open="connecting" :account="account" />
  </SettingsSection>
</template>

<style scoped>
.es-link { color: var(--accent-text); font-size: var(--fs-sm); font-weight: 500; }
.es-link:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; border-radius: var(--r-xs); }
</style>
