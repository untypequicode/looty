<script setup lang="ts">
import { Copy, ExternalLink } from 'lucide-vue-next'
import { api } from '~/composables/api'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { currentLocale, useI18n } from '~/composables/useI18n'
import type { PortalDomain } from '~/composables/usePortal'

/** Nom de domaine d'un portail (ADR 0028) : public, donné par un administrateur de l'instance (`editable`). */
const props = defineProps<{ portalId: string; domain: PortalDomain | null; mode: 'link' | 'password' | 'accounts'; online: boolean; editable: boolean }>()
const emit = defineEmits<{ changed: [] }>()
const { t } = useI18n()
const id = useId()
const guide = computed(() => `https://looty.untypequicode.fr${currentLocale() === 'fr' ? '/fr' : ''}/docs/host/portal-domains/`)
const name = ref(props.domain?.name ?? '')
watch(() => props.domain?.name, (v) => { name.value = v ?? '' })
const busy = ref<'save' | 'remove' | null>(null)
const differs = computed(() => !!name.value.trim() && name.value.trim().toLowerCase() !== props.domain?.name)
async function send(what: 'save' | 'remove', domain: string | null, done: string) {
  busy.value = what
  try {
    await api(`/api/admin/portals/${props.portalId}/domain`, { method: 'PUT', body: { domain } })
    toast.success(t(done))
    emit('changed')
  } catch { /* le message est déjà affiché */ } finally { busy.value = null }
}
async function save() {
  if (!differs.value) return
  if (await confirmDialog({ title: t('portal.domain.saveTitle'), message: t(`portal.domain.saveMessage.${props.mode}`), confirmLabel: t('portal.domain.saveDo') })) await send('save', name.value.trim(), 'portal.domain.saved')
}
async function remove() {
  if (await confirmDialog({ title: t('portal.domain.removeTitle', { domain: props.domain!.name }), message: t('portal.domain.removeMessage'), confirmLabel: t('portal.domain.remove'), danger: true })) await send('remove', null, 'portal.domain.removed')
}
function copy() { void navigator.clipboard.writeText(props.domain!.url); toast.success(t('common.linkCopied')) }
</script>

<template>
  <div class="pdom">
    <template v-if="domain">
      <p data-testid="portal-domain-public">{{ t(`portal.domain.public.${mode}`) }}</p>
      <div class="pdom-url"><code>{{ domain.url }}</code><UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="t('portal.domain.copy')" @click="copy" /><UiButton v-if="online" size="sm" variant="ghost" :icon="ExternalLink" :to="domain.url" target="_blank" external :aria-label="t('portal.domain.open')" /></div>
    </template>
    <p v-else>{{ t(editable ? 'portal.domain.hintAdmin' : 'portal.domain.hint') }}</p>
    <form v-if="editable" @submit.prevent="save">
      <label :for="id">{{ t(domain ? 'portal.domain.change' : 'portal.domain.label') }}</label>
      <div>
        <input :id="id" v-model="name" type="text" inputmode="url" autocomplete="off" autocapitalize="none" spellcheck="false" maxlength="260" :placeholder="t('portal.domain.placeholder')" :aria-describedby="`${id}-help`" data-testid="portal-domain" />
        <UiButton type="submit" :disabled="!differs" :loading="busy === 'save'">{{ t('common.save') }}</UiButton>
        <UiButton v-if="domain" variant="ghost" :loading="busy === 'remove'" @click="remove">{{ t('portal.domain.remove') }}</UiButton>
      </div>
      <small :id="`${id}-help`">{{ t('portal.domain.setup') }} <a :href="guide" target="_blank" rel="noopener">{{ t('portal.domain.guide') }}</a></small>
    </form>
  </div>
</template>

<style scoped>
.pdom p { margin: 2px 0 12px; color: var(--text-2); }
.pdom-url { display: flex; align-items: center; gap: 4px; margin-bottom: 12px; padding: 4px 4px 4px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); }
.pdom-url code { flex: 1; min-width: 0; padding: 4px 0; overflow-wrap: anywhere; font-family: var(--font-mono); font-size: var(--fs-sm); }
.pdom label { display: block; margin-bottom: 6px; font-weight: 500; }
.pdom form > div { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 6px; }
.pdom input { flex: 1 1 220px; min-width: 0; height: 34px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text); font-size: var(--fs-lg); }
.pdom input:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.pdom form :deep(.btn) { height: 34px; }
.pdom small a { color: var(--accent-text); }
.pdom small { display: block; color: var(--text-2); font-size: var(--fs-sm); }
@media (pointer: coarse) { .pdom input, .pdom form :deep(.btn) { height: 44px; } .pdom input { font-size: 16px; } }
</style>
