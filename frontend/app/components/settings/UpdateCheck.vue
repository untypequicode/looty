<script setup lang="ts">
import { useI18n } from '~/composables/useI18n'
import { useUpdateCheck } from '~/composables/useUpdateCheck'

/** Réglage « prévenir des nouvelles versions » : enregistré tout de suite, sans le bouton du formulaire. */
const { t } = useI18n()
const { data, choose } = useUpdateCheck()
</script>

<template>
  <SettingsSection anchor="updates" :title="t('updateCheck.title')">
    <SettingsRow :label="t('updateCheck.label')" :hint="data?.locked ? t('updateCheck.locked') : t('updateCheck.hint')">
      <UiSwitch :model-value="!!data?.enabled" :disabled="!data || data.locked" :aria-label="t('updateCheck.label')" data-testid="update-check" @update:model-value="(v: boolean) => choose(v).catch(() => {})" />
    </SettingsRow>
  </SettingsSection>
</template>
