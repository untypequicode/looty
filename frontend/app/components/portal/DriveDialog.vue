<script setup lang="ts">
import { ChevronRight, File as FileIcon, Folder, HardDrive } from 'lucide-vue-next'
import { fileSize, useDrive, type DriveItem } from '~/composables/useProjects'
import { useI18n } from '~/composables/useI18n'

/** Copie de fichiers du Drive dans le portail : la copie n'expire pas. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ wsId: string; busy: boolean }>()
const emit = defineEmits<{ copy: [ids: string[]] }>()
const { t } = useI18n()
const folder = ref('')
const none = ref('')
const picked = ref(new Map<string, string>())
watch(open, (v) => { if (v) { folder.value = ''; picked.value = new Map() } })
const { data } = useDrive(computed(() => (open.value ? props.wsId : '')), folder, none)
const crumbs = computed(() => folder.value.split('/').filter(Boolean).map((name, i, a) => ({ name, path: a.slice(0, i + 1).join('/') })))
function click(f: DriveItem) {
  if (f.is_dir) { folder.value = f.folder ? `${f.folder}/${f.name}` : f.name; return }
  const next = new Map(picked.value)
  if (!next.delete(f.id)) next.set(f.id, f.name)
  picked.value = next
}
</script>

<template>
  <UiDialog v-model:open="open" :title="t('portal.drive.title')" :description="t('portal.drive.hint')" :width="520">
    <nav class="dd-path" :aria-label="t('common.breadcrumb')">
      <button type="button" @click="folder = ''"><HardDrive :size="14" /> Drive</button>
      <template v-for="c in crumbs" :key="c.path"><ChevronRight :size="13" aria-hidden="true" /><button type="button" @click="folder = c.path">{{ c.name }}</button></template>
    </nav>
    <div class="dd-list">
      <button v-for="f in data?.items ?? []" :key="f.id" type="button" class="dd-row" :class="{ on: picked.has(f.id) }" :role="f.is_dir ? undefined : 'checkbox'" :aria-checked="f.is_dir ? undefined : picked.has(f.id)" @click="click(f)">
        <component :is="f.is_dir ? Folder : FileIcon" :size="16" aria-hidden="true" /><span>{{ f.name }}</span><small v-if="!f.is_dir">{{ fileSize(f.size) }}</small><ChevronRight v-else :size="14" aria-hidden="true" />
      </button>
      <p v-if="data && !data.items.length">{{ t('portal.drive.empty') }}</p>
    </div>
    <template #footer>
      <UiButton variant="ghost" @click="open = false">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="primary" :disabled="!picked.size" :loading="busy" @click="emit('copy', [...picked.keys()])">{{ picked.size ? t('portal.drive.submit', { count: picked.size }) : t('portal.drive.submitNone') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.dd-path { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-bottom: 8px; color: var(--text-2); }
.dd-path button { display: inline-flex; align-items: center; gap: 6px; padding: 4px 6px; border-radius: var(--r-sm); font-weight: 500; }
.dd-path button:hover { background: var(--bg-hover); color: var(--text); }
.dd-list { min-height: 160px; max-height: 46vh; overflow-y: auto; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.dd-row { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 40px; padding: 6px 12px; text-align: left; color: var(--text); font-size: var(--fs-lg); }
.dd-row + .dd-row { border-top: 1px solid var(--border); }
.dd-row:hover { background: var(--bg-hover); }
.dd-row.on { background: var(--bg-selected); box-shadow: inset 0 0 0 1px var(--accent); }
.dd-row span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
.dd-row small { color: var(--text-2); }
.dd-row svg { flex: none; color: var(--text-3); }
.dd-row:focus-visible, .dd-path button:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); }
.dd-list p { padding: 20px; margin: 0; text-align: center; color: var(--text-2); }
</style>
