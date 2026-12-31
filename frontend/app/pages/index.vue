<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import type { Workspace } from '~/types'
import { api } from '~/composables/api'
import { links, wsKeys } from '~/composables/useWorkspace'
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'
import { useSharedPages } from '~/composables/useShared'

const qc = useQueryClient()
const { user, logout } = useAuth()
const { t } = useI18n()
const ready = ref(false)
const name = ref('')
const creating = ref(false)
const { data: shared } = useSharedPages()

onMounted(async () => {
  const list = await qc.fetchQuery({
    queryKey: wsKeys.list,
    queryFn: async () => (await api<{ workspaces: Workspace[] }>('/api/workspaces')).workspaces,
  })
  const last = localStorage.getItem('looty.lastWorkspace')
  const target = list.find((w) => w.id === last) ?? list.find((w) => !w.personal) ?? list[0]
  if (target) return navigateTo(links.home(target.id), { replace: true })
  ready.value = true
})

// Sans espace partagé : on peut commencer seul, dans son espace perso.
async function startPersonal() {
  const p = await api<{ id: string }>('/api/workspaces/personal')
  await qc.invalidateQueries({ queryKey: wsKeys.list })
  navigateTo(`${links.start(p.id)}?first`)
}

async function create() {
  if (!name.value.trim()) return
  creating.value = true
  try {
    const r = await api<{ workspace: Workspace }>('/api/workspaces', { method: 'POST', body: { name: name.value.trim() } })
    await qc.invalidateQueries({ queryKey: wsKeys.list })
    navigateTo(`${links.start(r.workspace.id)}?first`)
  } finally {
    creating.value = false
  }
}
</script>

<template>
  <div v-if="!ready" class="onboard-wait"><UiSpinner :size="20" /></div>
  <AuthShell v-else :width="420" class="onboard">
    <h1 class="entry-title">{{ t('onboarding.welcome', { name: user?.name?.split(' ')[0] ?? '' }) }}</h1>
    <p class="entry-sub">{{ t('onboarding.subtitle') }}</p>
    <form class="form" @submit.prevent="create">
      <label class="field-label" for="onboard-name">{{ t('workspace.name') }}</label>
      <UiInput id="onboard-name" v-model="name" :placeholder="t('workspace.namePlaceholder')" size="lg" autofocus />
      <UiButton type="submit" variant="primary" size="lg" block :loading="creating" :disabled="!name.trim()">{{ t('workspace.create') }}</UiButton>
    </form>
    <UiButton variant="ghost" block @click="startPersonal">{{ t('personal.start') }}</UiButton>
    <p class="faint onboard-hint">{{ t('onboarding.inviteHint') }}</p>
    <div class="onboard-foot">
      <NuxtLink v-if="shared?.length" to="/shared" class="shared-link">{{ t('shared.link', { n: shared.length }) }}</NuxtLink>
      <button class="onboard-logout" @click="logout">{{ t('auth.logout') }}</button>
    </div>
  </AuthShell>
</template>

<style scoped>
.onboard-wait { min-height: 100dvh; display: grid; place-items: center; background: var(--bg); }
.form { display: flex; flex-direction: column; gap: 12px; margin-bottom: 8px; }
.onboard-hint { margin: 16px 0 0; font-size: var(--fs-sm); line-height: 1.5; text-align: center; }
.onboard-foot { display: flex; justify-content: space-between; align-items: center; gap: 12px; margin-top: 16px; padding-top: 12px; border-top: 1px solid var(--border); font-size: var(--fs-sm); }
.shared-link { color: var(--accent-text); font-weight: 500; }
.shared-link:hover, .onboard-logout:hover { text-decoration: underline; text-underline-offset: 3px; }
.onboard-logout { margin-left: auto; background: none; border: 0; padding: 4px 2px; color: var(--text-2); cursor: pointer; font: inherit; border-radius: var(--r-xs); }
.shared-link:focus-visible, .onboard-logout:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
