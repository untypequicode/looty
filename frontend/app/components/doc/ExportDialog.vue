<script setup lang="ts">
import { Check, Download, FileJson, FileText, FileCode2, Printer } from 'lucide-vue-next'
import type { Page } from '~/types'
import { useWorkspace } from '~/composables/useWorkspace'
import { useAuth } from '~/composables/useAuth'
import { useI18n } from '~/composables/useI18n'
import { toast } from '~/composables/useToast'
import { errorMessage } from '~/composables/api'

const open = defineModel<boolean>('open', { default: false })
/** Sans page : export de tout l'espace de travail. */
const props = defineProps<{ page?: Page | null; getHtml?: () => string }>()
const { wsId, workspace, pages } = useWorkspace()
const { user } = useAuth()
const { t } = useI18n()

const format = ref<'json' | 'markdown' | 'html' | 'pdf'>('json')
const FORMAT_NAMES = { json: 'Outline JSON', markdown: 'Markdown', html: 'HTML', pdf: 'PDF' } as const
const scope = ref<'page' | 'tree'>('tree')
const busy = ref(false)
const progress = ref(0)

const all = computed(() => pages.data.value ?? [])
function descendants(id: string): Page[] {
  return all.value.filter((p) => p.parent_id === id).flatMap((c) => [c, ...descendants(c.id)])
}
const subCount = computed(() => (props.page ? descendants(props.page.id).length : 0))
const selection = computed<Page[]>(() => {
  if (!props.page) return all.value
  const root = all.value.find((p) => p.id === props.page!.id) ?? props.page
  return scope.value === 'tree' ? [root, ...descendants(root.id)] : [root]
})

watch(open, (o) => { if (o) { progress.value = 0; scope.value = subCount.value ? 'tree' : 'page' } })

async function run() {
  if (!user.value) return
  busy.value = true
  try {
    const name = props.page ? props.page.title || t('docs.untitled') : workspace.data.value?.name ?? 'Looty'
    if (format.value === 'pdf') {
      // Impression (Enregistrer en PDF) : pages à la suite, une par feuille.
      const { printToPdf } = await import('~/editor/exportDoc')
      const { api } = await import('~/composables/api')
      const sections: { title: string; html: string }[] = []
      for (const [i, p] of selection.value.entries()) {
        const html = props.page && p.id === props.page.id && props.getHtml?.() ? props.getHtml() : (await api<Page>(`/api/workspaces/${wsId.value}/pages/${p.id}`)).content ?? ''
        sections.push({ title: p.title || t('docs.untitled'), html })
        progress.value = (i + 1) / selection.value.length
      }
      await printToPdf(name, sections)
      open.value = false
      return
    }
    const { buildExport } = await import('~/editor/outline')
    const blob = await buildExport({
      wsId: wsId.value,
      name,
      pages: selection.value,
      format: format.value,
      user: user.value,
      overrides: props.page && props.getHtml?.() ? { [props.page.id]: props.getHtml() } : undefined,
      onProgress: (d, total) => (progress.value = total ? d / total : 0),
    })
    const a = document.createElement('a')
    a.href = URL.createObjectURL(blob)
    a.download = `${name.replace(/[/\\?%*:|"<>]/g, '-').slice(0, 100)} (${FORMAT_NAMES[format.value]}).zip`
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 2000)
    toast.success(t('transfer.exported', { n: selection.value.length }))
    open.value = false
  } catch (e) {
    toast.error(errorMessage(e))
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiDialog v-model:open="open" :title="page ? t('transfer.exportPage') : t('transfer.exportWorkspace')" :description="t('transfer.exportHint')" :width="500" :closable="!busy">
    <div class="tf">
      <div class="tf-label">{{ t('transfer.format') }}</div>
      <div class="tf-choices" role="radiogroup" :aria-label="t('transfer.format')">
        <button class="tf-choice" :class="{ on: format === 'json' }" role="radio" :aria-checked="format === 'json'" @click="format = 'json'">
          <FileJson :size="18" />
          <span><b>Outline JSON</b><small>{{ t('transfer.jsonHint') }}</small></span>
          <Check v-if="format === 'json'" :size="15" class="tf-check" />
        </button>
        <button class="tf-choice" :class="{ on: format === 'markdown' }" role="radio" :aria-checked="format === 'markdown'" @click="format = 'markdown'">
          <FileText :size="18" />
          <span><b>Markdown</b><small>{{ t('transfer.markdownHint') }}</small></span>
          <Check v-if="format === 'markdown'" :size="15" class="tf-check" />
        </button>
        <button class="tf-choice" :class="{ on: format === 'html' }" role="radio" :aria-checked="format === 'html'" @click="format = 'html'">
          <FileCode2 :size="18" />
          <span><b>HTML</b><small>{{ t('exportFormats.htmlHint') }}</small></span>
          <Check v-if="format === 'html'" :size="15" class="tf-check" />
        </button>
        <button class="tf-choice" :class="{ on: format === 'pdf' }" role="radio" :aria-checked="format === 'pdf'" @click="format = 'pdf'">
          <Printer :size="18" />
          <span><b>PDF</b><small>{{ t('exportFormats.pdfHint') }}</small></span>
          <Check v-if="format === 'pdf'" :size="15" class="tf-check" />
        </button>
      </div>

      <template v-if="page">
        <div class="tf-label">{{ t('transfer.scope') }}</div>
        <UiSegmented
          v-model="scope"
          size="md"
          :options="[{ value: 'page', label: t('transfer.thisPage') }, { value: 'tree', label: subCount ? t('transfer.withSubpages', { n: subCount }) : t('transfer.noSubpages') }]"
        />
      </template>

      <p class="tf-summary">{{ t('transfer.summary', { n: selection.length }) }}</p>
      <div v-if="busy" class="tf-bar"><div :style="{ width: `${Math.round(progress * 100)}%` }" /></div>
    </div>
    <template #footer>
      <UiButton variant="ghost" :disabled="busy" @click="open = false">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="primary" :icon="format === 'pdf' ? Printer : Download" :loading="busy" :disabled="!selection.length" @click="run">{{ format === 'pdf' ? t('exportFormats.print') : t('transfer.export') }}</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.tf { display: flex; flex-direction: column; gap: 10px; }
.tf-label { font-size: var(--fs-sm); color: var(--text-2); font-weight: 500; margin-top: 4px; }
/* Formats : rangées à filet dans une carte calme, comme les autres dialogues. */
.tf-choices { display: flex; flex-direction: column; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); overflow: hidden; }
.tf-choice { display: flex; gap: 12px; align-items: center; text-align: left; padding: 10px 16px; color: var(--text); transition: background var(--dur-fast); }
.tf-choice + .tf-choice { border-top: 1px solid var(--border); }
.tf-choice > svg:first-child { color: var(--text-2); flex: none; }
.tf-choice:hover { background: var(--bg-hover); }
.tf-choice.on { background: var(--bg-selected, var(--accent-soft)); }
.tf-choice.on > svg:first-child { color: var(--accent-text); }
.tf-choice:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); }
.tf-choice span { flex: 1; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.tf-choice b { font-weight: 600; font-size: var(--fs-md); }
.tf-choice small { color: var(--text-2); font-size: var(--fs-sm); line-height: 1.35; }
.tf-check { color: var(--accent-text); flex: none; }
.tf-summary { margin: 4px 0 0; color: var(--text-2); font-size: var(--fs-sm); }
.tf-bar { height: 4px; border-radius: 2px; background: var(--bg-active); overflow: hidden; }
.tf-bar div { height: 100%; background: var(--accent); transition: width var(--dur) var(--ease-out); }
</style>
