<script setup lang="ts">
import { Mail } from 'lucide-vue-next'
import { useMailAccounts } from '~/composables/useMail'
import { useWorkspace, links } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'

/** Boîtes mail reliées : elles s'ajoutent et se règlent dans l'écran Mail. */
const { wsId } = useWorkspace()
const { t } = useI18n()
const { data: accounts } = useMailAccounts()
</script>

<template>
  <SettingsSection anchor="mailboxes" :title="t('settings.mailboxes.title')" :description="t('settings.mailboxes.hint')" :icon="Mail">
    <SettingsRow v-for="a in accounts ?? []" :key="a.id" :label="a.email">
      <UiButton size="sm" :to="links.mail(wsId, a.id)">{{ t('settings.mailboxes.open') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="accounts && !accounts.length" :label="t('settings.mailboxes.none')">
      <UiButton size="sm" :to="links.mail(wsId)">{{ t('settings.mailboxes.add') }}</UiButton>
    </SettingsRow>
  </SettingsSection>
</template>
