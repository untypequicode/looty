<script setup lang="ts">
import { AlertCircle, LogIn } from 'lucide-vue-next'
import { api, errorMessage } from '~/composables/api'
import { useI18n, currentLocale } from '~/composables/useI18n'
import { useDemo } from '~/composables/useDemo'
import { useQuery } from '@tanstack/vue-query'

const route = useRoute()
const { t } = useI18n()
const { isDemo, settingsLoaded, settingsFailed, refetchSettings } = useDemo()
const { data: cast } = useQuery({
  queryKey: ['demo-characters'],
  queryFn: () => api<{ key: string; name: string; role: string; color: [string, string] }[]>('/api/auth/demo/characters', { silent: true }),
  enabled: isDemo,
})
// Lien de partage d'un jeu de révision : la connexion reste requise (les tentatives sont personnelles).
const initials = (name: string) => name.split(' ').map((p) => p[0]).join('')
const providers = ref<{ id: string; name: string }[]>([])
const loading = ref(true)
// Comptes locaux activés sur l'instance (LOOTY_LOCAL_ACCOUNTS) : le formulaire adresse + mot de passe s'affiche.
const localOn = ref(false)
const redirectTarget = computed(() => (typeof route.query.redirect === 'string' ? route.query.redirect : '/'))
const redirecting = ref<string | null>(null)
// Échec avant de quitter Looty (fournisseur injoignable, par exemple) : affiché dans la carte, pas en notification.
const loginError = ref('')

const error = computed(() => {
  if (loginError.value) return loginError.value
  const e = route.query.error as string | undefined
  if (!e) return ''
  const key = `auth.errors.${e}`
  const msg = t(key)
  return msg === key ? t('auth.errors.generic') : msg
})

// Serveur injoignable (redémarrage, réseau) : on le dit et on réessaie, au lieu d'annoncer « aucun fournisseur ».
const providersFailed = ref(false)
async function loadProviders() {
  try {
    providers.value = await api('/api/auth/providers', { silent: true })
    providersFailed.value = false
  } catch {
    providersFailed.value = true
  } finally {
    loading.value = false
  }
}
const unreachable = computed(() => providersFailed.value || (settingsFailed.value && !settingsLoaded.value))
function retry() {
  if (settingsFailed.value || !settingsLoaded.value) refetchSettings()
  if (providersFailed.value) loadProviders()
}
let retryTimer: ReturnType<typeof setInterval> | undefined
watch(unreachable, (v) => {
  clearInterval(retryTimer)
  if (v) retryTimer = setInterval(retry, 5000)
})
onBeforeUnmount(() => clearInterval(retryTimer))
onMounted(loadProviders)

async function login(id: string) {
  redirecting.value = id
  loginError.value = ''
  try {
    const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/'
    const { url } = await api<{ url: string }>(`/api/auth/login/${id}?redirect=${encodeURIComponent(redirect)}`, { silent: true })
    window.location.href = url
  } catch (e) {
    loginError.value = errorMessage(e)
    redirecting.value = null
  }
}

// Démo : « Entrer dans la démo » crée la copie du visiteur et le connecte comme le personnage choisi.
async function enterDemo(key: string) {
  redirecting.value = key
  try {
    await api('/api/auth/demo/enter', { method: 'POST', body: { character: key, lang: currentLocale() } })
    window.location.href = typeof route.query.redirect === 'string' ? route.query.redirect : '/'
  } catch {
    redirecting.value = null
  }
}
useHead({ title: () => t('auth.login') })
</script>

<template>
  <AuthShell :width="380" class="login">
    <h1 class="entry-title">{{ t('auth.title') }}</h1>
    <p class="entry-sub">{{ t('auth.subtitle') }}</p>
    <div v-if="error" class="login-error" role="alert"><AlertCircle :size="16" />{{ error }}</div>
    <div v-if="isDemo" class="providers login-demo">
      <h2 class="demo-title">{{ t('demo.enter') }}</h2>
      <p class="faint">{{ t('demo.pick') }}</p>
      <button v-for="c in cast ?? []" :key="c.key" class="character" :disabled="!!redirecting" @click="enterDemo(c.key)">
        <span class="avatar" :style="{ background: c.color[0] }">{{ initials(c.name) }}</span>
        <span class="who"><strong>{{ c.name }}</strong><small>{{ t(`demo.roles.${c.role}`) }}</small></span>
      </button>
    </div>
    <div v-else class="providers">
      <div v-if="unreachable" class="login-unreachable" role="status">
        <p class="faint">{{ t('auth.unreachable') }}</p>
        <UiButton variant="secondary" size="sm" @click="retry">{{ t('auth.retry') }}</UiButton>
      </div>
      <template v-else-if="loading || !settingsLoaded">
        <div class="skeleton" style="height: 40px" />
      </template>
      <template v-else-if="providers.length">
        <UiButton
          v-for="(p, i) in providers"
          :key="p.id"
          :variant="i === 0 ? 'primary' : 'secondary'"
          size="lg"
          block
          :icon="LogIn"
          :loading="redirecting === p.id"
          :disabled="!!redirecting"
          @click="login(p.id)"
        >
          {{ t('auth.continueWith', { provider: p.name }) }}
        </UiButton>
      </template>
      <p v-else-if="!localOn" class="faint login-none">{{ t('auth.noProvider') }}</p>
      <AuthLocalLogin v-if="!loading && settingsLoaded && !unreachable" :redirect="redirectTarget" :has-providers="providers.length > 0" @ready="localOn = $event" />
    </div>
  </AuthShell>
</template>

<style scoped>
.providers { display: flex; flex-direction: column; gap: 8px; }
.login-unreachable { display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center; }
.login-unreachable p { margin: 0; }
.login-none { text-align: center; }
.login-error {
  display: flex; align-items: flex-start; gap: 8px; margin-bottom: 16px; padding: 10px 12px; border-radius: var(--r-md);
  background: var(--red-soft); border: 1px solid var(--red); color: var(--text); font-size: var(--fs-md); line-height: 1.4;
}
.login-error svg { flex: none; margin-top: 1px; color: var(--red); }
.demo-title { margin: 0; font-size: 16px; font-weight: 600; font-family: var(--font-display); }
.character {
  display: flex; align-items: center; gap: 12px; padding: 10px 12px; text-align: left; cursor: pointer;
  border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); color: var(--text);
  transition: background var(--dur) var(--ease), border-color var(--dur) var(--ease);
}
.character:hover:not(:disabled) { background: var(--bg-hover); border-color: var(--border-strong); }
.character:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.character:disabled { opacity: .6; cursor: default; }
.character .avatar { width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; color: var(--text-on-accent); font-weight: 600; font-size: 13px; font-family: var(--font-mono); }
.character .who { display: flex; flex-direction: column; }
.character small { color: var(--text-2); }
@media (prefers-reduced-motion: reduce) { .character { transition: none; } }
</style>
