<script setup lang="ts">
import { Copy, ExternalLink, KeyRound, Link2, Power, PowerOff, RefreshCw, Search, Users, UsersRound, X } from 'lucide-vue-next'
import { useDebounceFn } from '@vueuse/core'
import { api } from '~/composables/api'
import type { AccessChange, Portal } from '~/composables/usePortal'
import { confirmDialog } from '~/composables/useConfirm'
import { toast } from '~/composables/useToast'
import { useI18n } from '~/composables/useI18n'

/** Qui peut ouvrir le portail : un mode, son adresse, et la coupure immédiate. */
const props = defineProps<{ portal: Portal; refresh: () => Promise<unknown>; renew: () => Promise<unknown>; cut: () => Promise<unknown>; resume: () => Promise<unknown>; setAccess: (a: AccessChange) => Promise<unknown>; setOptions: (o: { closes_at?: string | null; copies?: boolean; indexed?: boolean; domain_redirect?: boolean }) => Promise<unknown> }>()
const { t, formatDateTime } = useI18n()
const busy = ref<string | null>(null)
async function run(name: string, f: () => Promise<unknown>, done: string) {
  busy.value = name
  try { await f(); toast.success(t(done)); return true } catch { return false } finally { busy.value = null }
}
function copy() { void navigator.clipboard.writeText(props.portal.url!); toast.success(t('common.linkCopied')) }
async function onRenew() {
  if (await confirmDialog({ title: t('portal.access.renewTitle'), message: t('portal.access.renewMessage') + (props.portal.domain ? ` ${t('portal.domain.renew', { domain: props.portal.domain.name })}` : ''), confirmLabel: t('portal.access.renew'), danger: true })) await run('renew', props.renew, 'portal.access.renewed')
}
async function onCut() {
  if (await confirmDialog({ title: t('portal.access.cutTitle'), message: t('portal.access.cutMessage'), confirmLabel: t('portal.access.cut'), danger: true })) await run('cut', props.cut, 'portal.access.cutDone')
}
async function onIndex(v: boolean) {
  if (v && !(await confirmDialog({ title: t('portal.access.indexTitle'), message: t('portal.access.indexMessage'), confirmLabel: t('portal.access.indexDo') }))) return
  await run('index', () => props.setOptions({ indexed: v }), 'portal.access.saved')
}
const canResume = computed(() => !props.portal.online && !props.portal.ended && props.portal.version !== null && !props.portal.must_publish && !props.portal.personal)

// --- Date de fin : à l'heure de cet appareil, comme elle est affichée ---
const local = (iso: string | null) => { if (!iso) return ''; const d = new Date(iso); return new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16) }
const end = ref(local(props.portal.closes_at))
watch(() => props.portal.closes_at, (v) => { end.value = local(v) })
const endChanged = computed(() => end.value !== local(props.portal.closes_at))
const saveEnd = (v: string) => run('end', () => props.setOptions({ closes_at: v ? new Date(v).toISOString() : null }), v ? 'portal.access.endSaved' : 'portal.access.endRemoved')

// --- Mode ---
type Mode = Portal['access']['mode']
const MODES = [{ id: 'link', icon: Link2 }, { id: 'password', icon: KeyRound }, { id: 'accounts', icon: Users }] as const
const mode = ref<Mode>(props.portal.access.mode)
watch(() => props.portal.access.mode, (m) => { mode.value = m })
const locked = (m: Mode) => m !== 'accounts' && props.portal.access.without_account === false
const password = ref('')
const scope = computed(() => props.portal.access.scope ?? 'instance')
async function pick(m: Mode) {
  if (m === mode.value || locked(m) || !props.portal.can_publish) return
  mode.value = m
  // Le mot de passe se choisit d'abord : jusque-là, l'accès en place reste celui d'avant.
  if (m === 'password' && !props.portal.access.has_password) return
  if (!(await run('mode', () => props.setAccess({ mode: m }), 'portal.access.saved'))) mode.value = props.portal.access.mode
}
async function savePassword() {
  if (await run('password', () => props.setAccess({ mode: 'password', password: password.value }), 'portal.access.passwordSaved')) password.value = ''
}
const people = computed(() => props.portal.access.people ?? [])
const groups = computed(() => props.portal.access.groups ?? [])
const save = (users: string[], gs: string[]) => run('people', () => props.setAccess({ mode: 'accounts', scope: 'chosen', users, groups: gs }), 'portal.access.saved')
const setScope = (s: 'instance' | 'chosen') => { if (s !== scope.value) void run('mode', () => props.setAccess({ mode: 'accounts', scope: s }), 'portal.access.saved') }

// --- Personnes et groupes ---
const query = ref('')
const hits = ref<{ kind: 'user' | 'group'; id: string; name: string; hint: string; avatar?: string | null }[]>([])
const search = useDebounceFn(async () => {
  const q = query.value.trim()
  if (q.length < 2) { hits.value = []; return }
  const [u, g] = await Promise.all([
    api<{ id: string; name: string; email: string; avatar_url?: string | null }[]>(`/api/users/search?q=${encodeURIComponent(q)}`, { silent: true }).catch(() => []),
    api<{ id: string; name: string; member_count: number }[]>(`/api/share/groups?q=${encodeURIComponent(q)}`, { silent: true }).catch(() => []),
  ])
  if (q !== query.value.trim()) return
  const have = new Set([...people.value, ...groups.value].map((x) => x.id))
  hits.value = [
    ...g.map((x) => ({ kind: 'group' as const, id: x.id, name: x.name, hint: t('sharing.groupCount', { count: x.member_count }) })),
    ...u.map((x) => ({ kind: 'user' as const, id: x.id, name: x.name, hint: x.email, avatar: x.avatar_url })),
  ].filter((x) => !have.has(x.id)).slice(0, 12)
}, 200)
watch(query, search)
async function add(h: (typeof hits.value)[number]) {
  query.value = ''
  hits.value = []
  const u = people.value.map((p) => p.id)
  const g = groups.value.map((x) => x.id)
  await save(h.kind === 'user' ? [...u, h.id] : u, h.kind === 'group' ? [...g, h.id] : g)
}
const drop = (id: string) => save(people.value.map((p) => p.id).filter((x) => x !== id), groups.value.map((g) => g.id).filter((x) => x !== id))
</script>

<template>
  <div class="ac">
    <p v-if="!portal.can_publish" class="ac-note">{{ t('portal.access.noRight') }}</p>
    <section>
      <h2>{{ t('portal.access.who') }}</h2>
      <p>{{ t('portal.access.whoHint') }}</p>
      <div class="ac-modes" role="radiogroup" :aria-label="t('portal.access.who')">
        <button v-for="m in MODES" :key="m.id" type="button" class="ac-mode" role="radio" :aria-checked="mode === m.id" :class="{ on: mode === m.id }" :disabled="!portal.can_publish || locked(m.id)" @click="pick(m.id)">
          <component :is="m.icon" :size="17" aria-hidden="true" />
          <span><b>{{ t(`portal.access.modes.${m.id}`) }}</b><small>{{ t(locked(m.id) ? 'portal.access.forbidden' : `portal.access.modeHints.${m.id}`) }}</small></span>
        </button>
      </div>
      <form v-if="mode === 'password' && portal.can_publish" class="ac-pw" @submit.prevent="savePassword">
        <label for="ac-pw">{{ t(portal.access.has_password ? 'portal.access.newPassword' : 'portal.access.choosePassword') }}</label>
        <div><input id="ac-pw" v-model="password" type="text" autocomplete="off" spellcheck="false" minlength="6" maxlength="200" :placeholder="t('portal.access.passwordMin')" /><UiButton type="submit" variant="primary" :disabled="password.trim().length < 6" :loading="busy === 'password'">{{ t('common.save') }}</UiButton></div>
        <small>{{ t(portal.access.has_password ? 'portal.access.newPasswordHint' : 'portal.access.choosePasswordHint') }}</small>
      </form>
      <div v-else-if="mode === 'accounts'" class="ac-acc">
        <label class="ac-radio"><input type="radio" name="ac-scope" :checked="scope === 'instance'" :disabled="!portal.can_publish" @change="setScope('instance')" /> {{ t('portal.access.everyone') }}</label>
        <label class="ac-radio"><input type="radio" name="ac-scope" :checked="scope === 'chosen'" :disabled="!portal.can_publish" @change="setScope('chosen')" /> {{ t('portal.access.chosen') }}</label>
        <template v-if="scope === 'chosen'">
          <div v-if="portal.can_publish" class="ac-find">
            <label class="ac-search"><Search :size="15" aria-hidden="true" /><input v-model="query" type="search" :placeholder="t('sharing.searchPlaceholder')" :aria-label="t('sharing.searchPlaceholder')" /></label>
            <ul v-if="hits.length" class="ac-hits">
              <li v-for="h in hits" :key="h.kind + h.id"><button type="button" @click="add(h)"><UsersRound v-if="h.kind === 'group'" :size="18" /><UiAvatar v-else :name="h.name" :src="h.avatar" :size="22" /><span><b>{{ h.name }}</b><small>{{ h.hint }}</small></span></button></li>
            </ul>
          </div>
          <ul v-if="people.length || groups.length" class="ac-list">
            <li v-for="g in groups" :key="g.id"><UsersRound :size="18" /><span><b>{{ g.name }}</b><small>{{ t('sharing.groupCount', { count: g.member_count }) }}</small></span><UiButton v-if="portal.can_publish" size="sm" variant="ghost" :icon="X" :aria-label="t('portal.access.removePerson', { name: g.name })" @click="drop(g.id)" /></li>
            <li v-for="p in people" :key="p.id"><UiAvatar :name="p.name" :src="p.avatar_url" :size="22" /><span><b>{{ p.name }}</b><small>{{ p.email }}</small></span><UiButton v-if="portal.can_publish" size="sm" variant="ghost" :icon="X" :aria-label="t('portal.access.removePerson', { name: p.name })" @click="drop(p.id)" /></li>
          </ul>
          <p v-else class="ac-none">{{ t('portal.access.nobody') }}</p>
        </template>
      </div>
    </section>
    <section v-if="portal.url">
      <h2>{{ t('portal.access.address') }}</h2>
      <p>{{ t(portal.version === null ? 'portal.access.addressAfter' : `portal.access.addressHints.${portal.access.mode}`) }}</p>
      <div class="ac-url"><code>{{ portal.url }}</code><UiButton size="sm" variant="ghost" :icon="Copy" :aria-label="t('portal.copy')" @click="copy" /><UiButton v-if="portal.online" size="sm" variant="ghost" :icon="ExternalLink" :to="portal.url" target="_blank" external :aria-label="t('portal.open')" /></div>
      <UiButton v-if="portal.can_publish" :icon="RefreshCw" :loading="busy === 'renew'" @click="onRenew">{{ t('portal.access.renew') }}</UiButton>
    </section>
    <section v-if="portal.domain || portal.can_edit">
      <h2>{{ t('portal.domain.title') }}</h2>
      <PortalDomain :portal-id="portal.id" :domain="portal.domain" :mode="portal.access.mode" :online="portal.online" :editable="portal.can_set_domain" @changed="refresh" />
      <div v-if="portal.domain && portal.access.mode !== 'accounts'" class="ac-redirect">
        <label class="ac-line"><UiSwitch :model-value="portal.domain.redirect !== false" :disabled="!portal.can_publish || busy === 'redirect'" :label="t('portal.domain.redirect')" data-testid="portal-redirect" @update:model-value="(v: boolean) => run('redirect', () => setOptions({ domain_redirect: v }), 'portal.access.saved')" />{{ t('portal.domain.redirect') }}</label>
        <small>{{ t('portal.domain.redirectHint') }}</small>
        <small v-if="portal.domain.redirect && !portal.domain.live" role="status">{{ t('portal.domain.redirectWait') }}</small>
      </div>
    </section>
    <section>
      <h2><label for="ac-end">{{ t('portal.access.end') }}</label></h2>
      <p>{{ portal.ended ? t('portal.access.endPassed', { date: formatDateTime(portal.closes_at!) }) : t('portal.access.endHint') }}</p>
      <form class="ac-end" @submit.prevent="saveEnd(end)">
        <input id="ac-end" v-model="end" type="datetime-local" :disabled="!portal.can_publish" data-testid="portal-end" />
        <UiButton v-if="portal.can_publish" type="submit" :disabled="!end || !endChanged" :loading="busy === 'end'">{{ t('common.save') }}</UiButton>
        <UiButton v-if="portal.can_publish && portal.closes_at" variant="ghost" :icon="X" :disabled="busy === 'end'" @click="saveEnd('')">{{ t('portal.access.endRemove') }}</UiButton>
      </form>
    </section>
    <section>
      <h2>{{ t('portal.access.copies') }}</h2>
      <p>{{ t('portal.access.copiesHint') }}</p>
      <label class="ac-line"><UiSwitch :model-value="portal.copies" :disabled="!portal.can_publish || busy === 'copies'" :label="t('portal.access.copiesLabel')" data-testid="portal-copies" @update:model-value="(v: boolean) => run('copies', () => setOptions({ copies: v }), 'portal.access.saved')" />{{ t('portal.access.copiesLabel') }}</label>
    </section>
    <section>
      <h2>{{ t('portal.access.index') }}</h2>
      <p>{{ t(portal.access.mode === 'link' ? 'portal.access.indexHint' : 'portal.access.indexClosed') }}</p>
      <label class="ac-line"><UiSwitch :model-value="portal.indexed" :disabled="!portal.can_publish || portal.access.mode !== 'link' || busy === 'index'" :label="t('portal.access.indexLabel')" data-testid="portal-indexed" @update:model-value="onIndex" />{{ t('portal.access.indexLabel') }}</label>
    </section>
    <section v-if="portal.online && portal.can_cut">
      <h2>{{ t('portal.access.cut') }}</h2>
      <p>{{ t('portal.access.cutHint') }}</p>
      <UiButton variant="danger" :icon="PowerOff" :loading="busy === 'cut'" @click="onCut">{{ t('portal.access.cut') }}</UiButton>
    </section>
    <section v-else-if="canResume && portal.can_publish">
      <h2>{{ t('portal.access.resume') }}</h2>
      <p>{{ t('portal.access.resumeHint') }}</p>
      <UiButton :icon="Power" :loading="busy === 'resume'" @click="run('resume', resume, 'portal.access.resumed')">{{ t('portal.access.resume') }}</UiButton>
    </section>
  </div>
</template>

<style scoped>
.ac { display: flex; flex-direction: column; gap: 36px; max-width: 640px; }
.ac h2 { margin: 0; font-size: 15px; font-weight: 600; }
.ac p { margin: 2px 0 12px; color: var(--text-2); }
.ac .ac-note { margin: 0; }
.ac-modes { border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.ac-mode { display: flex; align-items: flex-start; gap: 12px; width: 100%; padding: 12px 14px; text-align: left; color: var(--text); }
.ac-mode + .ac-mode { border-top: 1px solid var(--border); }
.ac-mode:first-child { border-radius: var(--r-md) var(--r-md) 0 0; }
.ac-mode:last-child { border-radius: 0 0 var(--r-md) var(--r-md); }
.ac-mode:hover:not(:disabled):not(.on) { background: var(--bg-hover); }
.ac-mode.on { background: var(--bg-selected); box-shadow: inset 0 0 0 2px var(--accent); }
.ac-mode:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--border-focus); }
.ac-mode:disabled:not(.on) { color: var(--text-2); }
.ac-mode > svg { flex: none; margin-top: 2px; color: var(--text-2); }
.ac-mode.on > svg { color: var(--accent-text); }
.ac-mode b, .ac-list b, .ac-hits b { display: block; font-weight: 600; overflow-wrap: anywhere; }
.ac small { display: block; color: var(--text-2); font-size: var(--fs-sm); overflow-wrap: anywhere; }
.ac-pw { margin-top: 16px; }
.ac-pw label { display: block; margin-bottom: 6px; font-weight: 500; }
.ac-pw > div { display: flex; gap: 8px; margin-bottom: 6px; }
.ac-pw input { flex: 1; min-width: 0; height: 34px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text); font-size: var(--fs-lg); }
.ac-pw input:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.ac-pw :deep(.btn), .ac-end :deep(.btn) { height: 34px; }
.ac-end { display: flex; flex-wrap: wrap; gap: 8px; }
.ac-end input { height: 34px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text); font: inherit; font-size: var(--fs-lg); }
.ac-end input:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.ac-redirect { display: grid; gap: 6px; margin-top: 16px; }
.ac-line { display: flex; align-items: center; gap: 10px; width: fit-content; }
.ac-acc { display: flex; flex-direction: column; gap: 10px; margin-top: 16px; }
.ac-radio { display: flex; align-items: center; gap: 9px; width: fit-content; cursor: pointer; }
.ac-radio input { accent-color: var(--accent); width: 16px; height: 16px; margin: 0; }
.ac-find { position: relative; margin-top: 4px; }
.ac-search { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text-2); }
.ac-search:focus-within { border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.ac-search input { flex: 1; min-width: 0; border: 0; outline: none; background: none; color: var(--text); font-size: var(--fs-lg); }
.ac-hits, .ac-list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.ac-hits { position: absolute; z-index: 5; left: 0; right: 0; top: 42px; max-height: 300px; overflow-y: auto; border: 0; background: var(--bg-elevated); box-shadow: var(--shadow-lg); }
.ac-hits button, .ac-list li { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px 12px; text-align: left; color: var(--text); }
.ac-hits button:hover, .ac-hits button:focus-visible { outline: none; background: var(--bg-hover); }
.ac-list li + li { border-top: 1px solid var(--border); }
.ac-list span:not(.avatar), .ac-hits span:not(.avatar) { flex: 1; min-width: 0; }
.ac .ac-none { margin: 0; }
.ac-url { display: flex; align-items: center; gap: 4px; margin-bottom: 12px; padding: 4px 4px 4px 12px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); }
.ac-url code { flex: 1; min-width: 0; padding: 4px 0; overflow-wrap: anywhere; font-family: var(--font-mono); font-size: var(--fs-sm); }
@media (pointer: coarse) { .ac-end input, .ac-end :deep(.btn) { height: 44px; font-size: 16px; } .ac-pw input, .ac-pw :deep(.btn), .ac-search { height: 44px; } .ac-pw input, .ac-search input { font-size: 16px; } .ac-radio { min-height: 36px; } }
</style>
