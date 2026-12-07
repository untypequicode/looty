<script setup lang="ts">
import { LogIn } from 'lucide-vue-next'
import gsap from 'gsap'
import { api, errorMessage } from '~/composables/api'
import { useI18n, currentLocale } from '~/composables/useI18n'
import { useDemo } from '~/composables/useDemo'
import { useQuery } from '@tanstack/vue-query'

const route = useRoute()
const { t } = useI18n()
const { isDemo } = useDemo()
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
const card = ref<HTMLElement | null>(null)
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

onMounted(async () => {
  try {
    providers.value = await api('/api/auth/providers', { silent: true })
  } finally {
    loading.value = false
  }
  await nextTick()
  if (card.value) gsap.fromTo(card.value.children, { opacity: 0, y: 10 }, { opacity: 1, y: 0, duration: 0.5, stagger: 0.07, ease: 'power3.out' })
})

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
  <div class="login">
    <div ref="card" class="card">
      <AuthBrand class="brand" />
      <h1>{{ t('auth.title') }}</h1>
      <p class="muted">{{ t('auth.subtitle') }}</p>
      <div v-if="error" class="error">{{ error }}</div>
      <div v-if="isDemo" class="providers">
        <h2 class="demo-title">{{ t('demo.enter') }}</h2>
        <p class="faint">{{ t('demo.pick') }}</p>
        <button v-for="c in cast ?? []" :key="c.key" class="character" :disabled="!!redirecting" @click="enterDemo(c.key)">
          <span class="avatar" :style="{ background: c.color[0] }">{{ initials(c.name) }}</span>
          <span class="who"><strong>{{ c.name }}</strong><small>{{ t(`demo.roles.${c.role}`) }}</small></span>
        </button>
      </div>
      <div v-else class="providers">
        <template v-if="loading">
          <div class="skeleton" style="height: 38px" />
        </template>
        <template v-else-if="providers.length">
          <UiButton
            v-for="p in providers"
            :key="p.id"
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
        <p v-else-if="!localOn" class="faint">{{ t('auth.noProvider') }}</p>
        <AuthLocalLogin v-if="!loading" :redirect="redirectTarget" :has-providers="providers.length > 0" @ready="localOn = $event" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.login { min-height: 100dvh; display: grid; place-items: center; padding: 24px; background: var(--bg); }
.card { width: 100%; max-width: 380px; text-align: left; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-lg); box-shadow: var(--shadow-card); padding: 28px; }
.brand { margin-bottom: 24px; }
h1 { margin: 0; font-size: var(--fs-xl); font-weight: 600; letter-spacing: -0.02em; font-family: var(--font-display); }
.muted { margin: 6px 0 22px; color: var(--text-2); }
.providers { display: flex; flex-direction: column; gap: 8px; }
.error {
  margin-bottom: 16px; padding: 10px 12px; border-radius: var(--r-md);
  background: var(--red-soft); color: var(--red); font-size: var(--fs-md);
}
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
</style>
