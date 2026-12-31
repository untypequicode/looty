<script setup lang="ts">
import { Upload, Download } from 'lucide-vue-next'
import { useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'

/** Import et export de l'espace. */
const { wsId, workspace, isAdmin, canWriteRole: canWrite } = useWorkspace()
const { t } = useI18n()
const personal = computed(() => !!workspace.data.value?.personal)
const importOpen = ref(false)
const exportOpen = ref(false)
function exportSpace() {
  toast(t('data.exportStarted'))
  window.location.href = `/api/workspaces/${wsId.value}/export`
}
</script>

<template>
  <SettingsSection :title="t('transfer.sectionTitle')" :description="t('transfer.sectionHint')">
    <SettingsRow v-if="canWrite" anchor="import" :label="t('transfer.importTitle')" :hint="t('transfer.importRowHint')">
      <UiButton size="sm" :icon="Upload" @click="importOpen = true">{{ t('transfer.import') }}</UiButton>
    </SettingsRow>
    <SettingsRow anchor="export" :label="t('transfer.exportWorkspace')" :hint="t('transfer.exportRowHint')">
      <UiButton size="sm" :icon="Download" @click="exportOpen = true">{{ t('transfer.export') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="isAdmin && !personal" anchor="export-space" :label="t('data.exportSpaceTitle')" :hint="t('data.exportSpaceHint')">
      <UiButton size="sm" :icon="Download" @click="exportSpace">{{ t('data.exportSpaceButton') }}</UiButton>
    </SettingsRow>
    <DocImportDialog v-model:open="importOpen" />
    <DocExportDialog v-model:open="exportOpen" />
  </SettingsSection>
</template>
