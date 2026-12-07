<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import gsap from 'gsap'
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
const card = ref<HTMLElement | null>(null)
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
  await nextTick()
  if (card.value) gsap.fromTo(card.value.children, { opacity: 0, y: 12 }, { opacity: 1, y: 0, duration: 0.5, stagger: 0.06, ease: 'power3.out' })
})

// Sans espace partagé : on peut commencer seul, dans son espace perso.
async function startPersonal() {
  const p = await api<{ id: string }>('/api/workspaces/personal')
  await qc.invalidateQueries({ queryKey: wsKeys.list })
  navigateTo(links.home(p.id))
}

async function create() {
  if (!name.value.trim()) return
  creating.value = true
  try {
    const r = await api<{ workspace: Workspace }>('/api/workspaces', { method: 'POST', body: { name: name.value.trim() } })
    await qc.invalidateQueries({ queryKey: wsKeys.list })
    navigateTo(links.home(r.workspace.id))
  } finally {
    creating.value = false
  }
}
</script>

<template>
  <div class="onboard">
    <div v-if="!ready" class="center"><UiSpinner :size="20" /></div>
    <div v-else ref="card" class="card">
      <AuthBrand class="brand" />
      <h1>{{ t('onboarding.welcome', { name: user?.name?.split(' ')[0] ?? '' }) }}</h1>
      <p class="muted">{{ t('onboarding.subtitle') }}</p>
      <form class="form" @submit.prevent="create">
        <label class="field-label">{{ t('workspace.name') }}</label>
        <UiInput v-model="name" :placeholder="t('workspace.namePlaceholder')" size="lg" autofocus />
        <UiButton type="submit" variant="primary" size="lg" block :loading="creating" :disabled="!name.trim()">{{ t('workspace.create') }}</UiButton>
      </form>
      <UiButton variant="ghost" block @click="startPersonal">{{ t('personal.start') }}</UiButton>
      <p class="faint hint">{{ t('onboarding.inviteHint') }}</p>
      <NuxtLink v-if="shared?.length" to="/shared" class="shared-link">{{ t('shared.link', { n: shared.length }) }}</NuxtLink>
      <button class="faint logout" @click="logout">{{ t('auth.logout') }}</button>
    </div>
  </div>
</template>

<style scoped>
.onboard { min-height: 100dvh; display: grid; place-items: center; padding: 24px; background: var(--bg); }
.center { display: grid; place-items: center; }
.shared-link { display: inline-block; margin-top: 12px; color: var(--accent-text); font-weight: 500; }
.card { width: 100%; max-width: 420px; text-align: left; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-lg); box-shadow: var(--shadow-card); padding: 28px; }
.brand { margin-bottom: 24px; }
h1 { margin: 0; font-size: var(--fs-xl); font-weight: 600; letter-spacing: -0.02em; font-family: var(--font-display); }
.muted { margin: 6px 0 24px; color: var(--text-2); }
.form { display: flex; flex-direction: column; gap: 12px; margin-bottom: 8px; }
.hint { margin-top: 20px; font-size: var(--fs-sm); line-height: 1.5; }
.logout { margin-top: 12px; font-size: var(--fs-sm); text-decoration: underline; }
</style>
