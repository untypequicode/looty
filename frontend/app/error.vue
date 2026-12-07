<script setup lang="ts">
import type { NuxtError } from '#app'
import { Home } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'

// Page d'erreur de l'application : adresse inconnue (404) ou erreur inattendue, avec un seul retour vers l'accueil.
const props = defineProps<{ error: NuxtError }>()
const { t } = useI18n()
const notFound = computed(() => props.error?.statusCode === 404)
const code = computed(() => props.error?.statusCode ?? 500)
const title = computed(() => (notFound.value ? t('errorPage.notFoundTitle') : t('errorPage.title')))
useHead(() => ({ title: title.value }))
const goHome = () => clearError({ redirect: '/' })
</script>

<template>
  <main class="error-page">
    <section class="error-card" role="alert">
      <AppLogoMark :size="32" />
      <p class="error-code">{{ code }}</p>
      <h1 class="error-title">{{ title }}</h1>
      <p class="error-text">{{ notFound ? t('errorPage.notFoundText') : t('errorPage.text') }}</p>
      <UiButton variant="primary" :icon="Home" class="error-action" @click="goHome">{{ t('common.backHome') }}</UiButton>
    </section>
  </main>
</template>

<style scoped>
.error-page { min-height: 100vh; display: grid; place-items: center; padding: 24px; background: var(--bg); color: var(--text); font-family: var(--font); }
.error-card { width: min(420px, 100%); display: grid; justify-items: center; gap: 10px; padding: 40px 32px; text-align: center; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--r-md); box-shadow: var(--shadow-card); }
.error-code { margin: 12px 0 0; font-family: var(--font-mono); font-size: var(--fs-sm); color: var(--text-2); }
.error-title { margin: 0; font-family: var(--font-display); font-size: 24px; font-weight: var(--h-w, 700); letter-spacing: var(--h-ls, -.01em); color: var(--text); }
.error-text { margin: 0; max-width: 34ch; font-size: var(--fs-md); line-height: 1.5; color: var(--text-2); }
.error-action { margin-top: 14px; }
</style>
