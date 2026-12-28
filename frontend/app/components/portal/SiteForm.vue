<script setup lang="ts">
import { Paperclip, Send, X } from 'lucide-vue-next'
import { fileSize } from '~/composables/useProjects'
import { useI18n } from '~/composables/useI18n'

/** Formulaire du visiteur : un commentaire, ou une contribution avec un fichier. Aucun compte, et rien n'est affiché avant validation. */
const props = defineProps<{ kind: 'comment' | 'contribution'; url: string }>()
const emit = defineEmits<{ sent: [] }>()
const { t } = useI18n()
const id = useId()
const MAX = 20 * 1024 * 1024
const author = ref('')
const body = ref('')
const website = ref('')
const file = ref<File | null>(null)
const input = ref<HTMLInputElement | null>(null)
const state = ref<'idle' | 'sending' | 'sent'>('idle')
const error = ref<string | null>(null)
const KNOWN: Record<string, string> = { too_many_messages: 'tooMany', portal_messages_full: 'full', portal_file_too_big: 'tooBig', not_found: 'closed' }
const ready = computed(() => !!body.value.trim() || !!file.value)
function pick(f: File | null | undefined) {
  error.value = null
  if (f && f.size > MAX) { error.value = 'tooBig'; return }
  file.value = f ?? null
  if (input.value) input.value.value = ''
}
async function send() {
  if (!ready.value || state.value === 'sending') return
  state.value = 'sending'
  error.value = null
  try {
    const init: RequestInit = { method: 'POST', credentials: 'same-origin' }
    if (props.kind === 'comment') Object.assign(init, { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ author: author.value, body: body.value, website: website.value }) })
    else {
      const f = new FormData()
      f.append('author', author.value)
      f.append('body', body.value)
      f.append('website', website.value)
      if (file.value) f.append('file', file.value)
      init.body = f
    }
    const r = await fetch(props.url, init)
    if (!r.ok) throw new Error((await r.json().catch(() => null))?.error ?? '')
    body.value = ''
    file.value = null
    state.value = 'sent'
    emit('sent')
  } catch (e) {
    error.value = KNOWN[(e as Error).message] ?? 'failed'
    state.value = 'idle'
  }
}
</script>

<template>
  <p v-if="state === 'sent'" class="sf-ok" role="status">{{ t(`portal.form.sent.${kind}`) }} <button type="button" @click="state = 'idle'">{{ t('portal.form.again') }}</button></p>
  <form v-else class="sf" @submit.prevent="send">
    <label :for="`${id}-n`">{{ t('portal.form.name') }}</label>
    <input :id="`${id}-n`" v-model="author" type="text" maxlength="60" autocomplete="name" />
    <label :for="`${id}-b`">{{ t(`portal.form.body.${kind}`) }}</label>
    <textarea :id="`${id}-b`" v-model="body" rows="4" maxlength="4000" />
    <!-- Piège à robots : caché à tous, lecteurs d'écran compris. -->
    <input v-model="website" class="sf-trap" type="text" name="website" tabindex="-1" autocomplete="off" aria-hidden="true" />
    <template v-if="kind === 'contribution'">
      <p v-if="file" class="sf-file"><Paperclip :size="15" aria-hidden="true" /><span>{{ file.name }} <small>{{ fileSize(file.size) }}</small></span><UiButton size="sm" variant="ghost" :icon="X" :aria-label="t('portal.form.dropFile')" @click="pick(null)" /></p>
      <UiButton v-else :icon="Paperclip" @click="input?.click()">{{ t('portal.form.addFile') }}</UiButton>
      <input ref="input" type="file" hidden data-testid="portal-form-file" @change="pick(($event.target as HTMLInputElement).files?.[0])" />
    </template>
    <p v-if="error" class="sf-bad" role="alert">{{ t(`portal.form.errors.${error}`) }}</p>
    <div class="sf-end"><UiButton type="submit" variant="primary" :icon="Send" :disabled="!ready" :loading="state === 'sending'">{{ t('portal.form.send') }}</UiButton><small>{{ t(`portal.form.note.${kind}`) }}</small></div>
  </form>
</template>

<style scoped>
.sf { display: flex; flex-direction: column; align-items: flex-start; }
.sf label { margin-bottom: 6px; font-weight: 500; }
.sf input[type=text]:not(.sf-trap), .sf textarea { width: 100%; margin-bottom: 14px; padding: 9px 11px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text); font: inherit; font-size: var(--fs-lg); }
.sf input[type=text]:not(.sf-trap) { max-width: 320px; height: 40px; }
.sf textarea { line-height: 1.55; resize: vertical; }
.sf :is(input, textarea):focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.sf-trap { position: absolute; width: 1px; height: 1px; opacity: 0; pointer-events: none; }
.sf-file { display: flex; align-items: center; gap: 8px; max-width: 100%; margin: 0; padding: 4px 4px 4px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); }
.sf-file svg { flex: none; }
.sf-file span { min-width: 0; overflow-wrap: anywhere; }
.sf small { color: var(--text-2); font-size: var(--fs-sm); line-height: 1.45; }
.sf-bad { margin: 12px 0 0; color: var(--red); }
.sf-end { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 14px; margin-top: 14px; }
.sf-end small { flex: 1 1 240px; }
.sf-ok { margin: 0; padding: 12px 14px; border-radius: var(--r-md); background: var(--green-soft); line-height: 1.5; }
.sf-ok button { color: inherit; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; border-radius: var(--r-xs); }
.sf-ok button:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
@media (pointer: coarse) { .sf input[type=text]:not(.sf-trap), .sf textarea { font-size: 16px; } .sf input[type=text]:not(.sf-trap), .sf :deep(.btn) { height: 44px; } }
</style>
