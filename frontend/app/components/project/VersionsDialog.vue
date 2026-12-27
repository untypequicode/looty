<script setup lang="ts">
import { Undo2 } from 'lucide-vue-next'
import { api } from '~/composables/api'
import { signedVia } from '~/composables/useMcp'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Fichiers tels qu'ils étaient avant qu'un outil d'IA relié les remplace ou les supprime (ADR 0027), 30 jours. */
interface Version { id: string; path: string; via: string; author_name: string | null; created_at: string; size: number }
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ projectId: string }>()
const emit = defineEmits<{ restored: [] }>()
const { t, formatDateTime } = useI18n()
const list = ref<Version[] | null>(null)
const failed = ref(false)
const busy = ref<string | null>(null)
async function load() {
  failed.value = false
  try { list.value = await api<Version[]>(`/api/projects/${props.projectId}/versions`, { silent: true }) } catch { failed.value = true }
}
watch(open, (v) => { if (v) { list.value = null; void load() } })
async function restore(v: Version) {
  busy.value = v.id
  try {
    await api(`/api/projects/${props.projectId}/versions/${v.id}/restore`, { method: 'POST' })
    toast.success(t('projects.versions.done', { path: v.path }))
    emit('restored')
    await load()
  } catch { /* message déjà montré */ } finally { busy.value = null }
}
</script>

<template>
  <UiDialog v-model:open="open" :title="t('projects.versions.title')" :description="t('projects.versions.hint')" :width="560">
    <UiEmpty v-if="failed" :title="t('projects.versions.failed')"><UiButton @click="load">{{ t('portal.publishing.retry') }}</UiButton></UiEmpty>
    <div v-else-if="!list" class="skeleton" style="height: 120px" />
    <p v-else-if="!list.length" class="pv-none">{{ t('projects.versions.none') }}</p>
    <ul v-else class="pv">
      <li v-for="v in list" :key="v.id">
        <span><b>{{ v.path }}</b><small>{{ formatDateTime(v.created_at) }} · {{ signedVia(v.author_name ?? '?', v.via) }}</small></span>
        <UiButton size="sm" :icon="Undo2" :loading="busy === v.id" :disabled="!!busy" @click="restore(v)">{{ t('projects.versions.restore') }}</UiButton>
      </li>
    </ul>
  </UiDialog>
</template>

<style scoped>
.pv-none { margin: 0; color: var(--text-2); }
.pv { margin: 0; padding: 0; list-style: none; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.pv li { display: flex; align-items: center; gap: 12px; padding: 8px 12px; }
.pv li + li { border-top: 1px solid var(--border); }
.pv span { flex: 1; min-width: 0; }
.pv b { display: block; font-weight: 600; overflow-wrap: anywhere; }
.pv small { color: var(--text-2); font-size: var(--fs-sm); }
</style>
