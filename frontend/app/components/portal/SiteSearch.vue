<script setup lang="ts">
import { Search } from 'lucide-vue-next'
import { useDebounceFn } from '@vueuse/core'
import type { PortalHit } from '~/composables/usePortalSite'
import { useI18n } from '~/composables/useI18n'

/** Recherche dans le portail : titres et textes de la version lue, résultats au fil de la frappe. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ search: (q: string) => Promise<PortalHit[]> }>()
const { t } = useI18n()
const query = ref('')
const hits = ref<PortalHit[] | null>(null)
const failed = ref(false)
const active = ref(0)
const input = ref<HTMLInputElement | null>(null)
let seq = 0
const run = useDebounceFn(async () => {
  const q = query.value.trim()
  const n = ++seq
  failed.value = false
  if (q.length < 2) { hits.value = null; return }
  try {
    const r = await props.search(q)
    if (n === seq) { hits.value = r; active.value = 0 }
  } catch { if (n === seq) { hits.value = null; failed.value = true } }
}, 180)
watch(query, run)
watch(open, (v) => { if (v) { query.value = ''; hits.value = null; failed.value = false; nextTick(() => setTimeout(() => input.value?.focus(), 40)) } })
function go(h: PortalHit | undefined) {
  if (!h?.path) return
  open.value = false
  navigateTo(h.path)
}
function onKey(e: KeyboardEvent) {
  const n = hits.value?.length ?? 0
  if (!n) return
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault()
    active.value = (active.value + (e.key === 'ArrowDown' ? 1 : n - 1)) % n
    nextTick(() => document.getElementById(`psr-${active.value}`)?.scrollIntoView({ block: 'nearest' }))
  } else if (e.key === 'Enter') { e.preventDefault(); go(hits.value![active.value]) }
}
</script>

<template>
  <UiDialog v-model:open="open" headless top :width="620">
    <div class="sr">
      <label class="sr-in"><Search :size="18" aria-hidden="true" /><input ref="input" v-model="query" type="search" role="combobox" aria-expanded="true" aria-controls="psr-list" :aria-activedescendant="hits?.length ? `psr-${active}` : undefined" :placeholder="t('portal.site.searchIn')" :aria-label="t('portal.site.searchIn')" @keydown="onKey" /><button type="button" @click="open = false">{{ t('common.close') }}</button></label>
      <ul v-if="hits?.length" id="psr-list" class="sr-list" role="listbox">
        <li v-for="(h, i) in hits" :id="`psr-${i}`" :key="h.key" role="option" :aria-selected="i === active" :class="{ on: i === active }" @mousemove="active = i" @click="go(h)">
          <b>{{ h.title || t('docs.untitled') }}</b>
          <span v-if="h.match">{{ h.before }}<mark>{{ h.match }}</mark>{{ h.after }}</span>
        </li>
      </ul>
      <p v-else-if="hits || failed" class="sr-none" role="status">{{ t(failed ? 'portal.site.failed' : 'portal.site.noHit', { q: query.trim() }) }}</p>
    </div>
  </UiDialog>
</template>

<style scoped>
.sr { margin: -14px -20px; }
.sr-in { display: flex; align-items: center; gap: 12px; padding: 0 8px 0 18px; color: var(--text-2); }
.sr-in input { flex: 1; min-width: 0; height: 54px; border: 0; outline: none; background: none; color: var(--text); font-size: 16px; }
.sr-in input::-webkit-search-cancel-button { display: none; }
.sr-in button { height: 36px; padding: 0 12px; border-radius: var(--r-sm); color: var(--text-2); }
.sr-in button:hover { background: var(--bg-hover); color: var(--text); }
.sr-in button:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.sr-list { list-style: none; margin: 0; padding: 6px; max-height: min(60vh, 480px); overflow-y: auto; border-top: 1px solid var(--border); }
.sr-list li { display: flex; flex-direction: column; gap: 3px; padding: 10px 12px; border-radius: var(--r-sm); cursor: pointer; }
.sr-list li.on { background: var(--bg-active); }
.sr-list b { color: var(--text); font-size: var(--fs-lg); font-weight: 600; overflow-wrap: anywhere; }
.sr-list span { color: var(--text-2); line-height: 1.5; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow-wrap: anywhere; }
.sr-list mark { padding: 0 1px; border-radius: 2px; background: var(--accent-soft); color: var(--text); font-weight: 600; }
.sr-none { margin: 0; padding: 22px 18px; border-top: 1px solid var(--border); color: var(--text-2); text-align: center; }
</style>
