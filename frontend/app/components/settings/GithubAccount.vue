<script setup lang="ts">
import { Github, Link2Off, TriangleAlert } from 'lucide-vue-next'
import { useQueryClient } from '@tanstack/vue-query'
import { api } from '~/composables/api'
import { connectGithub, githubMeKey, useGithubMe } from '~/composables/useGithub'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'
import { confirmDialog } from '~/composables/useConfirm'

const { t } = useI18n()
const qc = useQueryClient()
const { data } = useGithubMe()

const busy = ref(false)
async function connect() {
  busy.value = true
  try { await connectGithub() } catch { busy.value = false }
}
async function disconnect() {
  if (!(await confirmDialog({ title: t('github.disconnectTitle'), message: t('github.disconnectMessage'), confirmLabel: t('github.disconnect'), danger: true }))) return
  await api('/api/user/github', { method: 'DELETE' })
  qc.invalidateQueries({ queryKey: githubMeKey })
}

const TOKEN_PAGE = 'https://github.com/settings/tokens/new?scopes=public_repo&description=Looty'
const adding = ref(false)
const token = ref('')
const saving = ref(false)
async function saveToken() {
  if (!token.value.trim()) return
  saving.value = true
  try {
    await api('/api/user/github/public-token', { method: 'PUT', body: { token: token.value.trim() } })
    adding.value = false
    token.value = ''
    toast.success(t('github.tokenSaved'))
  } catch { /* `api` a déjà affiché l'erreur */ } finally {
    saving.value = false
    qc.invalidateQueries({ queryKey: githubMeKey })
  }
}
async function removeToken() {
  if (!(await confirmDialog({ title: t('github.tokenRemoveTitle'), message: t('github.tokenRemoveMessage'), confirmLabel: t('github.tokenRemove'), danger: true }))) return
  await api('/api/user/github/public-token', { method: 'DELETE' })
  qc.invalidateQueries({ queryKey: githubMeKey })
}
</script>

<template>
  <SettingsSection anchor="github-account" v-if="data?.available" title="GitHub" :icon="Github" :description="`${t('github.accountHint')} ${t('github.scope')}`">
    <SettingsRow :label="data.account ? `@${data.account.login}` : t('github.notConnected')" :hint="data.account?.broken ? t('errors.github_reconnect') : undefined">
      <TriangleAlert v-if="data.account?.broken" :size="16" class="warn" aria-hidden="true" />
      <UiButton v-if="data.account" size="sm" variant="ghost" :icon="Link2Off" @click="disconnect">{{ t('github.disconnect') }}</UiButton>
      <UiButton v-if="!data.account || data.account.broken" size="sm" variant="primary" :loading="busy" @click="connect">{{ data.account ? t('github.reconnect') : t('github.connect') }}</UiButton>
    </SettingsRow>
    <SettingsRow v-if="data.account" :label="t('github.token')" :hint="t(data.account.public_token ? 'github.tokenOn' : 'github.tokenHint')">
      <UiButton v-if="data.account.public_token" size="sm" variant="ghost" @click="removeToken">{{ t('github.tokenRemove') }}</UiButton>
      <UiButton v-else-if="!adding" size="sm" @click="adding = true">{{ t('github.tokenAdd') }}</UiButton>
    </SettingsRow>
    <form v-if="data.account && adding && !data.account.public_token" class="token" @submit.prevent="saveToken">
      <p class="token-text">{{ t('github.tokenSteps') }} <a :href="TOKEN_PAGE" target="_blank" rel="noopener">{{ t('github.tokenCreate') }}</a></p>
      <p class="token-text">{{ t('github.tokenRisk') }}</p>
      <UiInput v-model="token" type="password" autocomplete="off" :aria-label="t('github.token')" placeholder="ghp_…" />
      <div class="token-actions">
        <UiButton size="sm" variant="ghost" @click="adding = false; token = ''">{{ t('common.cancel') }}</UiButton>
        <UiButton size="sm" type="submit" variant="primary" :loading="saving" :disabled="!token.trim()">{{ t('common.save') }}</UiButton>
      </div>
    </form>
  </SettingsSection>
</template>

<style scoped>
.warn { color: var(--orange); }
.token { display: flex; flex-direction: column; gap: 10px; padding: 12px 16px 16px; }
.token-text { margin: 0; color: var(--text-2); line-height: 1.5; }
.token-text a { color: var(--text); font-weight: 500; text-decoration: underline; }
.token-actions { display: flex; justify-content: flex-end; gap: 8px; }
</style>
