<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import { Users } from 'lucide-vue-next'
import { api } from '~/composables/api'
import { links, wsKeys } from '~/composables/useWorkspace'
import { useI18n } from '~/composables/useI18n'

const route = useRoute()
const qc = useQueryClient()
const { t } = useI18n()
const token = route.params.token as string
const invite = ref<{ workspace_id: string; workspace_name: string; role: string; member_count: number; already_member: boolean } | null>(null)
const invalid = ref(false)
const joining = ref(false)

onMounted(async () => {
  try {
    invite.value = await api(`/api/invites/${token}`, { silent: true })
  } catch {
    invalid.value = true
  }
})

async function join() {
  joining.value = true
  try {
    const r = await api<{ workspace_id: string }>(`/api/invites/${token}/accept`, { method: 'POST' })
    await qc.invalidateQueries({ queryKey: wsKeys.list })
    navigateTo(links.home(r.workspace_id))
  } finally {
    joining.value = false
  }
}
</script>

<template>
  <AuthShell :width="400" :brand="!invalid" class="invite">
    <UiEmpty v-if="invalid" :icon="Users" :title="t('invite.invalid')" :description="t('invite.invalidHint')">
      <UiButton variant="primary" to="/">{{ t('common.backHome') }}</UiButton>
    </UiEmpty>
    <template v-else-if="invite">
      <p class="invite-lead">{{ t('invite.youreInvited') }}</p>
      <h1 class="entry-title">{{ invite.workspace_name }}</h1>
      <p class="entry-sub">{{ t('invite.details', { count: invite.member_count, role: t(`roles.${invite.role}`) }) }}</p>
      <UiButton v-if="invite.already_member" variant="primary" size="lg" block :to="links.home(invite.workspace_id)">{{ t('invite.open') }}</UiButton>
      <UiButton v-else variant="primary" size="lg" block :loading="joining" @click="join">{{ t('invite.join') }}</UiButton>
    </template>
    <div v-else class="skeleton" style="height: 160px" />
  </AuthShell>
</template>

<style scoped>
.invite-lead { margin: 0 0 6px; text-align: center; color: var(--text-2); font-size: var(--fs-md); }
</style>
