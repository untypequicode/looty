<script setup lang="ts">
import { FileQuestion, KeyRound, LogIn, RefreshCw, UserX } from 'lucide-vue-next'
import type { PortalRefusal } from '~/composables/usePortalSite'
import { useI18n } from '~/composables/useI18n'

/** Porte d'un portail : indisponible, mot de passe, connexion. Rien du contenu n'est montré, pas même son titre. */
const props = defineProps<{ refusal: PortalRefusal; address?: string | null; unlock: (password: string) => Promise<'ok' | 'wrong' | 'wait' | 'error'> }>()
const emit = defineEmits<{ retry: [] }>()
const { t } = useI18n()
const route = useRoute()
const password = ref('')
const busy = ref(false)
const problem = ref<'wrong' | 'wait' | 'error' | null>(null)
const input = ref<HTMLInputElement | null>(null)
/** Sur le domaine du portail, il n'y a pas de session : on se connecte à l'adresse habituelle, au même document. */
const usual = computed(() => (props.address ? props.address + (route.params.item ? `/${String(route.params.item)}` : '') : null))
onMounted(() => {
  input.value?.focus()
  if (usual.value) location.replace(usual.value)
})
async function submit() {
  if (!password.value.trim() || busy.value) return
  busy.value = true
  problem.value = null
  const r = await props.unlock(password.value)
  busy.value = false
  if (r === 'ok') return
  problem.value = r
  await nextTick()
  input.value?.select()
}
const login = () => navigateTo({ path: '/login', query: { redirect: route.fullPath } })
</script>

<template>
  <main class="gt">
    <AuthBrand class="gt-brand" />
    <form v-if="refusal === 'password'" class="gt-card" @submit.prevent="submit">
      <KeyRound :size="22" :stroke-width="1.7" class="gt-ic" aria-hidden="true" />
      <h1>{{ t('portal.gate.password') }}</h1>
      <p>{{ t('portal.gate.passwordHint') }}</p>
      <label for="gt-pw">{{ t('portal.gate.label') }}</label>
      <input id="gt-pw" ref="input" v-model="password" type="password" autocomplete="current-password" :aria-invalid="!!problem" :aria-describedby="problem ? 'gt-err' : undefined" />
      <p v-if="problem" id="gt-err" class="gt-err" role="alert">{{ t(`portal.gate.${problem}`) }}</p>
      <UiButton type="submit" variant="primary" size="lg" block :loading="busy" :disabled="!password.trim()">{{ t('portal.gate.enter') }}</UiButton>
    </form>
    <UiEmpty v-else-if="refusal === 'signin'" :icon="LogIn" :title="t('portal.gate.signIn')" :description="t('portal.gate.signInHint')"><UiButton v-if="usual" variant="primary" :to="usual" external>{{ t('portal.gate.goSignIn') }}</UiButton><UiButton v-else variant="primary" @click="login">{{ t('auth.login') }}</UiButton></UiEmpty>
    <UiEmpty v-else-if="refusal === 'noaccess'" :icon="UserX" :title="t('portal.gate.noAccess')" :description="t('portal.gate.noAccessHint')" />
    <UiEmpty v-else :icon="FileQuestion" :title="t(refusal === 'missing' ? 'portal.site.gone' : 'portal.site.failed')" :description="t(refusal === 'missing' ? 'portal.site.goneHint' : 'portal.site.failedHint')">
      <UiButton v-if="refusal === 'error'" :icon="RefreshCw" @click="emit('retry')">{{ t('portal.site.retry') }}</UiButton>
    </UiEmpty>
  </main>
</template>

<style scoped>
.gt { grid-column: 1 / -1; grid-row: 1 / -1; overflow-y: auto; padding: 12vh 18px 48px; }
.gt-brand { justify-content: center; margin-bottom: 24px; }
.gt-card { display: flex; flex-direction: column; max-width: 380px; margin: 0 auto; padding: 28px 24px; border: 1px solid var(--border-strong); border-radius: var(--r-lg); background: var(--bg-elevated); box-shadow: var(--shadow-card); }
.gt-ic { color: var(--accent-text); }
.gt-card h1 { margin: 12px 0 4px; font-family: var(--font-display); font-size: 20px; font-weight: 600; line-height: 1.3; }
.gt-card p { margin: 0 0 18px; color: var(--text-2); line-height: 1.5; }
.gt-card label { margin-bottom: 6px; font-weight: 500; }
.gt-card input { height: 44px; margin-bottom: 14px; padding: 0 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text); font-size: 16px; }
.gt-card input:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.gt-card input[aria-invalid='true'] { border-color: var(--red); }
.gt-card .gt-err { margin: -6px 0 14px; color: var(--text); font-weight: 500; }
</style>
