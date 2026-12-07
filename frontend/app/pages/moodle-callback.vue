<script setup lang="ts">
import { AlertCircle, CheckCircle2 } from 'lucide-vue-next'
import { api, errorMessage } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'

/**
 * Retour du portail officiel Moodle dans le navigateur : le gestionnaire de protocole
 * web+looty ouvre cette page avec la clé (?link=web+looty://token=…). La page qui a
 * lancé la connexion (fenêtre parente) connecte le compte ; sinon on le fait ici.
 */
definePageMeta({ layout: false })
const { t } = useI18n()
const route = useRoute()
const error = ref('')
const done = ref(false)

onMounted(async () => {
  const link = typeof route.query.link === 'string' ? route.query.link : ''
  const ws = localStorage.getItem('looty.moodle.pending')
  if (!link) { error.value = t('errors.moodle_invalid_token'); return }
  if (window.opener && !window.opener.closed) {
    window.opener.postMessage({ type: 'looty-moodle-token', link }, location.origin)
    done.value = true
    setTimeout(() => window.close(), 400)
    return
  }
  if (!ws) { error.value = t('moodle.callbackNoWorkspace'); return }
  try {
    await api(`/api/workspaces/${ws}/moodle/connect`, { method: 'POST', body: { token: link }, silent: true })
    localStorage.removeItem('looty.moodle.pending')
    done.value = true
    // La page Moodle restée ouverte (lien avec la fenêtre perdu après le passage par le
    // site Moodle) se met à jour ; la fenêtre de connexion se ferme.
    try { new BroadcastChannel('looty-moodle').postMessage({ type: 'connected', ws }) } catch { /* ancien navigateur */ }
    if (window.name === 'looty-moodle') setTimeout(() => window.close(), 400)
    else navigateTo(`/w/${ws}/moodle`, { replace: true })
  } catch (e) { error.value = errorMessage(e) }
})
</script>

<template>
  <AuthShell :width="380" class="cb" aria-live="polite">
    <template v-if="error">
      <AlertCircle :size="28" class="cb-icon cb-icon-err" />
      <p class="entry-sub cb-text">{{ error }}</p>
    </template>
    <template v-else-if="done">
      <CheckCircle2 :size="28" class="cb-icon cb-icon-ok" />
      <p class="entry-sub cb-text">{{ t('moodle.callbackDone') }}</p>
    </template>
    <template v-else>
      <UiSpinner :size="22" class="cb-icon" />
      <p class="entry-sub cb-text">{{ t('moodle.callbackWorking') }}</p>
    </template>
  </AuthShell>
</template>

<style scoped>
.cb-icon { align-self: center; margin-bottom: 12px; color: var(--text-2); }
.cb-icon-err { color: var(--red); }
.cb-icon-ok { color: var(--green); }
.cb-text { margin: 0; }
</style>
