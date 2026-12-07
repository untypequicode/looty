<script setup lang="ts">
import { Copy, KeyRound, CircleAlert, ExternalLink } from 'lucide-vue-next'
import { api, errorMessage } from '~/composables/api'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'

/** Inscription du second facteur (TOTP) : clé, code de contrôle, puis codes de secours à noter. */
const emit = defineEmits<{ done: [loggedIn: boolean] }>()
const { t } = useI18n()
const secret = ref('')
const url = ref('')
const code = ref('')
const busy = ref(false)
const error = ref('')
const recovery = ref<string[] | null>(null)
const loggedIn = ref(false)

onMounted(async () => {
  try {
    const r = await api<{ secret: string; otpauth_url: string }>('/api/auth/local/totp/setup', { method: 'POST', silent: true })
    secret.value = r.secret
    url.value = r.otpauth_url
  } catch (e) {
    error.value = errorMessage(e)
  }
})

async function confirm() {
  busy.value = true
  error.value = ''
  try {
    const r = await api<{ recovery_codes: string[]; logged_in: boolean }>('/api/auth/local/totp/confirm', { method: 'POST', body: { code: code.value }, silent: true })
    recovery.value = r.recovery_codes
    loggedIn.value = r.logged_in
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
const grouped = computed(() => secret.value.match(/.{1,4}/g)?.join(' ') ?? '')
function copyCodes() {
  navigator.clipboard.writeText((recovery.value ?? []).join('\n'))
  toast.success(t('common.copied'))
}
</script>

<template>
  <div class="enrol auth-enrol">
    <template v-if="!recovery">
      <h2 class="auth-title">{{ t('local.enrolTitle') }}</h2>
      <p class="auth-hint">{{ t('local.enrolStep1') }}</p>
      <div class="secret auth-secret" data-testid="totp-secret">{{ grouped }}</div>
      <a v-if="url" :href="url" class="open auth-link"><ExternalLink :size="14" aria-hidden="true" />{{ t('local.openInApp') }}</a>
      <p class="auth-hint">{{ t('local.enrolStep2') }}</p>
      <form class="stack auth-form" @submit.prevent="confirm">
        <UiInput v-model="code" inputmode="numeric" autocomplete="one-time-code" maxlength="7" placeholder="123456" class="mono" :aria-label="t('local.enrolStep2')" autofocus />
        <div v-if="error" class="error auth-error" role="alert"><CircleAlert :size="16" aria-hidden="true" /><span>{{ error }}</span></div>
        <UiButton type="submit" variant="primary" block :icon="KeyRound" :loading="busy" :disabled="!secret || code.replace(/\s/g, '').length < 6">{{ t('local.confirm') }}</UiButton>
      </form>
    </template>
    <template v-else>
      <h2 class="auth-title">{{ t('local.recoveryTitle') }}</h2>
      <p class="auth-hint">{{ t('local.recoveryHint') }}</p>
      <ul class="codes auth-codes" data-testid="recovery-codes"><li v-for="c in recovery" :key="c">{{ c }}</li></ul>
      <div class="stack">
        <UiButton :icon="Copy" block @click="copyCodes">{{ t('local.copyCodes') }}</UiButton>
        <UiButton variant="primary" block @click="emit('done', loggedIn)">{{ t('local.savedCodes') }}</UiButton>
      </div>
    </template>
  </div>
</template>

<style scoped>
.enrol { text-align: left; display: flex; flex-direction: column; gap: 12px; }
h2 { margin: 0 0 2px; font-size: 20px; line-height: 1.2; font-weight: 600; letter-spacing: -0.01em; font-family: var(--font-display); color: var(--text); text-wrap: balance; }
p { margin: 0; }
.auth-hint { color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; max-width: 60ch; }
.stack { display: flex; flex-direction: column; gap: 10px; }
.mono, .mono :deep(input) { font-family: var(--font-mono); letter-spacing: .12em; }
.secret { font-family: var(--font-mono); font-size: 16px; letter-spacing: .08em; padding: 10px 16px; border-radius: var(--r-md); background: var(--bg-card); border: 1px solid var(--border); box-shadow: var(--shadow-card); color: var(--text); word-break: break-all; user-select: all; }
.open { display: inline-flex; align-items: center; gap: 6px; align-self: flex-start; color: var(--accent-text); font-size: var(--fs-md); text-decoration: underline; text-underline-offset: 3px; border-radius: var(--r-xs); }
.open:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.codes { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: 1fr 1fr; font-family: var(--font-mono); font-size: var(--fs-md); color: var(--text); border-radius: var(--r-md); background: var(--bg-card); border: 1px solid var(--border); box-shadow: var(--shadow-card); overflow: hidden; user-select: all; }
.codes li { padding: 10px 16px; border-top: 1px solid var(--border); }
.codes li:nth-child(-n+2) { border-top: 0; }
.codes li:nth-child(even) { border-left: 1px solid var(--border); }
.error { display: flex; align-items: flex-start; gap: 8px; padding: 10px 12px; border-radius: var(--r-md); background: var(--red-soft); border: 1px solid var(--red); color: var(--text); font-size: var(--fs-md); line-height: 1.4; }
.error svg { flex: none; margin-top: 1px; color: var(--red); }
</style>
