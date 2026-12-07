<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { FlaskConical } from 'lucide-vue-next'
import { api } from '~/composables/api'
import { useAuth } from '~/composables/useAuth'
import { useDemo } from '~/composables/useDemo'
import { useI18n, currentLocale } from '~/composables/useI18n'

// Bandeau permanent de la démo : prévient de l'effacement et permet de changer de personnage dans la même copie.
const { isDemo } = useDemo()
const { t } = useI18n()
const { user } = useAuth()
const { data: cast } = useQuery({
  queryKey: ['demo-characters'],
  queryFn: () => api<{ key: string; name: string; role: string }[]>('/api/auth/demo/characters', { silent: true }),
  enabled: isDemo,
})
const current = computed(() => cast.value?.find((c) => c.name === user.value?.name)?.key ?? '')

// Hauteur réservée au bandeau : les mises en page plein écran la retirent de leur hauteur.
onMounted(() => watchEffect(() => document.documentElement.style.setProperty('--demo-banner-h', isDemo.value ? '32px' : '0px')))

async function switchTo(e: Event) {
  const key = (e.target as HTMLSelectElement).value
  if (!key) return
  await api('/api/auth/demo/enter', { method: 'POST', body: { character: key, lang: currentLocale() } })
  window.location.href = '/'
}
</script>

<template>
  <div v-if="isDemo" class="demo-banner" role="note">
    <span class="demo-text"><FlaskConical :size="14" aria-hidden="true" />{{ t('demo.banner') }}</span>
    <select v-if="cast?.length" :value="current" :aria-label="t('demo.switch')" @change="switchTo">
      <option v-for="c in cast" :key="c.key" :value="c.key">{{ c.name }} · {{ t(`demo.roles.${c.role}`) }}</option>
    </select>
    <a href="https://looty.untypequicode.fr" target="_blank" rel="noopener">{{ t('demo.host') }}</a>
  </div>
</template>

<style scoped>
/* Barre calme en jetons (pas de dégradé). Classes stables : .demo-banner, .demo-text. */
.demo-banner {
  --demo-banner-h: 32px;
  display: flex; gap: 12px; justify-content: center; align-items: center; height: var(--demo-banner-h); overflow: hidden; white-space: nowrap;
  padding: 0 12px; background: var(--bg-card); color: var(--text-2); border-bottom: 1px solid var(--border);
  font-size: var(--fs-sm); text-align: center;
}
.demo-text { display: inline-flex; align-items: center; gap: 6px; overflow: hidden; text-overflow: ellipsis; }
.demo-text svg { flex: none; color: var(--text-2); }
.demo-banner a { flex: none; color: var(--accent-text); font-weight: 500; text-decoration: underline; }
.demo-banner a:focus-visible, .demo-banner select:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.demo-banner select { flex: none; max-width: 40vw; cursor: pointer; background: var(--bg-input); color: var(--text); border: 1px solid var(--border); border-radius: var(--r-md); padding: 2px 6px; font: inherit; }
</style>
