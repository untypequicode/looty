<script setup lang="ts">
import { useWelcome } from '~/composables/useWelcome'
import { useWorkspace } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'

const { wsId, workspace } = useWorkspace()
const { steps, shown, hide, creator } = useWelcome(wsId)
const { t } = useI18n()
</script>

<template>
  <HomeStepsCard
    v-if="shown" class="home-welcome" :title="creator ? t('welcome.title') : t('welcome.joined', { name: workspace.data.value?.name ?? '' })"
    :hide-label="t('welcome.hide')" :steps="steps" @hide="hide()"
  />
</template>
