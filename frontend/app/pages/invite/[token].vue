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
  <div class="invite">
    <div class="card">
      <template v-if="invalid">
        <UiEmpty :icon="Users" :title="t('invite.invalid')" :description="t('invite.invalidHint')">
          <UiButton to="/">{{ t('common.backHome') }}</UiButton>
        </UiEmpty>
      </template>
      <template v-else-if="invite">
        <AuthBrand class="brand" />
        <p class="faint">{{ t('invite.youreInvited') }}</p>
        <h1>{{ invite.workspace_name }}</h1>
        <p class="muted">{{ t('invite.details', { count: invite.member_count, role: t(`roles.${invite.role}`) }) }}</p>
        <UiButton v-if="invite.already_member" variant="primary" size="lg" block :to="links.home(invite.workspace_id)">{{ t('invite.open') }}</UiButton>
        <UiButton v-else variant="primary" size="lg" block :loading="joining" @click="join">{{ t('invite.join') }}</UiButton>
      </template>
      <div v-else class="skeleton" style="height: 180px" />
    </div>
  </div>
</template>

<style scoped>
.invite { min-height: 100dvh; display: grid; place-items: center; padding: 24px; background: var(--bg); }
.card { width: 100%; max-width: 400px; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-lg); box-shadow: var(--shadow-card); padding: 28px; }
.brand { margin-bottom: 24px; }
h1 { margin: 4px 0 6px; font-size: var(--fs-xl); font-weight: 600; letter-spacing: -0.02em; font-family: var(--font-display); }
.muted { margin: 0 0 24px; color: var(--text-2); }
</style>
