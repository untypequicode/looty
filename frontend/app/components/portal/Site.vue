<script setup lang="ts">
import { ArrowLeft, ArrowRight, CloudOff, Download, FileQuestion, Menu, MessageSquareText, Moon, Search, RefreshCw, Sun, X } from 'lucide-vue-next'
import { usePortalSite, useRendering, type PortalItem } from '~/composables/usePortalSite'
import { forceAppearance, usePortalMode } from '~/composables/useTheme'
import { externalOnClick } from '~/editor/visitorMode'
import { workspacePreamble } from '~/editor/mathScope'
import { homeEntry, isPortalDoc, neighbours, readingOrder, trail, type PortalEntry } from '~/utils/portalNav'
import { useEventListener, useMediaQuery } from '@vueuse/core'
import { useLayer } from '~/composables/useLayer'
import { useI18n } from '~/composables/useI18n'

/**
 * Un portail tel que le visiteur le lit (ADR 0028) : menu, document, sommaire, page précédente et suivante.
 * `base` : routes de la version en ligne, ou du portail en préparation (aperçu de qui compose).
 */
const props = defineProps<{ base: string; itemKey: string | null }>()
const { t, formatDate } = useI18n()
const router = useRouter()
const route = useRoute()
/** Continue sur le domaine du portail, au même document ; l'ancienne adresse ne reste pas dans l'historique. */
function leave(to: string) {
  const item = String(route.params.item ?? '')
  location.replace(`${to}/${/^(?:[^/]*-)?[a-z0-9]{10}$/.test(item) ? encodeURIComponent(item) : ''}${route.hash}`)
}
const { site, refusal, gateLook, gateAddress, load, item, search, offline, unlock, closedNow } = usePortalSite(toRef(props, 'base'), leave)

// --- Apparence : thème et couleur du portail ; clair ou sombre, au choix du visiteur ---
const { dark, toggle: toggleMode } = usePortalMode()
watch(site, (s) => {
  if (!s) return
  forceAppearance({ look: s.theme, accent: s.accent })
  useRendering(s)
})
onMounted(() => { externalOnClick.value = true; void load() })
onBeforeUnmount(() => {
  externalOnClick.value = false
  workspacePreamble.value = ''
  forceAppearance(null)
})
watch(gateLook, (l) => { if (l) forceAppearance({ look: l.theme, accent: l.accent }) })
watch(() => props.base, () => void load())

// --- Document ouvert ---
const nav = computed(() => site.value?.nav ?? [])
const entry = computed(() => {
  if (!site.value) return null
  return props.itemKey ? trail(nav.value, props.itemKey).at(-1) ?? null : homeEntry(nav.value, site.value.home)
})
const doc = shallowRef<PortalItem | null>(null)
const failed = ref<'missing' | 'error' | null>(null)
/** Un PDF, un notebook ou des diapositives demandent plus de largeur que du texte. */
const wide = computed(() => tiles.value || !!doc.value && (!['page', 'study'].includes(doc.value.type) || !!doc.value.canvas))
const around = computed(() => (entry.value ? neighbours(nav.value, entry.value.key) : { prev: null, next: null }))
const scroller = ref<HTMLElement | null>(null)
const article = ref<HTMLElement | null>(null)

/** Le texte est rendu par l'éditeur, un peu après le composant : sommaire et ancre attendent qu'il soit là. */
async function rendered() {
  await nextTick()
  for (let i = 0; i < 40 && doc.value?.html && !article.value?.querySelector('.psite-body .ProseMirror'); i++) await new Promise((r) => setTimeout(r, 25))
  await new Promise((r) => requestAnimationFrame(r))
}

async function show() {
  const e = entry.value
  failed.value = null
  if (!site.value) return
  if (!e) { doc.value = null; if (props.itemKey) failed.value = 'missing'; else scroller.value?.scrollTo({ top: 0 }); return }
  // Section : sa page d'index se construit avec le menu, rien à charger.
  if (!e.path) { doc.value = null; scroller.value?.scrollTo({ top: 0 }); return }
  if (doc.value?.key !== e.key) doc.value = null
  try {
    const it = await item(e.key)
    if (entry.value?.key !== e.key) return
    useRendering(site.value, it)
    doc.value = it
    await rendered()
    if (entry.value?.key === e.key) arrive()
  } catch (err) {
    if (closedNow(err)) return
    if (entry.value?.key === e.key) failed.value = [401, 403, 404].includes((err as { status?: number }).status ?? 0) ? 'missing' : 'error'
  }
}
watch([entry, site], show)

// --- Sommaire ---
const headings = ref<{ id: string; text: string; level: number }[]>([])
const active = ref<string | null>(null)
function arrive() {
  const els = Array.from(article.value?.querySelectorAll<HTMLElement>('.psite-body :is(h1, h2, h3)[id]') ?? []).filter((el) => el.textContent?.trim())
  const top = Math.min(...els.map((el) => Number(el.tagName[1])), 3)
  headings.value = els.map((el) => ({ id: el.id, text: el.textContent ?? '', level: Number(el.tagName[1]) - top }))
  const target = route.hash ? document.getElementById(decodeURIComponent(route.hash.slice(1))) : null
  if (target) target.scrollIntoView()
  else scroller.value?.scrollTo({ top: 0 })
  onScroll()
}
let frame = 0
function onScroll() {
  cancelAnimationFrame(frame)
  frame = requestAnimationFrame(() => {
    const limit = (scroller.value?.getBoundingClientRect().top ?? 0) + 96
    let cur: string | null = null
    for (const h of headings.value) {
      const y = document.getElementById(h.id)?.getBoundingClientRect().top
      if (y !== undefined && y <= limit) cur = h.id
      else break
    }
    active.value = cur ?? headings.value[0]?.id ?? null
  })
}
onBeforeUnmount(() => cancelAnimationFrame(frame))
const tocOpen = ref(false)
function jump(id: string) {
  tocOpen.value = false
  history.replaceState(history.state, '', `#${encodeURIComponent(id)}`)
  const calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  document.getElementById(id)?.scrollIntoView({ behavior: calm ? 'auto' : 'smooth', block: 'start' })
}
watch(entry, () => { headings.value = []; tocOpen.value = false })

// Liens du texte : ceux du portail restent dans l'application, les autres s'ouvrent à côté.
function onLink(e: MouseEvent) {
  const a = (e.target as HTMLElement | null)?.closest?.('a[href]') as HTMLAnchorElement | null
  if (!a || e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || a.hasAttribute('download')) return
  const url = new URL(a.href, location.href)
  if (url.origin === location.origin && site.value && isPortalDoc(site.value.path, url.pathname)) {
    e.preventDefault()
    router.push(url.pathname + url.hash)
  } else if (url.origin === location.origin && url.pathname === location.pathname && url.hash) {
    e.preventDefault()
    jump(decodeURIComponent(url.hash.slice(1)))
  } else if (/^https?:$/.test(url.protocol)) {
    e.preventDefault()
    window.open(url.href, '_blank', 'noopener,noreferrer')
  }
}

// --- Menu : sections ouvertes, branche courante dépliée ; tiroir sur petit écran ---
const open = ref(new Set<string>())
watch(nav, (n) => { open.value = new Set([...open.value, ...n.filter((e) => e.type === 'section').map((e) => e.key)]) })
watch(entry, (e) => { if (e) open.value = new Set([...open.value, ...trail(nav.value, e.key).map((x) => x.key)]) })
function fold(key: string) {
  const next = new Set(open.value)
  if (!next.delete(key)) next.add(key)
  open.value = next
}
/** Accueil en tuiles : aucun document ouvert. */
const tiles = computed(() => !!site.value && !props.itemKey && site.value.home.type === 'tiles' && nav.value.length > 0)

// --- Menu en haut (grand écran) : ses entrées, et l'arborescence de celle où l'on est ---
const top = computed(() => site.value?.menu === 'top')
const branch = computed(() => (entry.value ? trail(nav.value, entry.value.key)[0] ?? null : null))
const tabPath = (e: PortalEntry) => e.path ?? e.index ?? readingOrder(e.children)[0]?.path ?? site.value!.path
/** Page d'index d'une section ouverte. */
const sectionIndex = computed(() => (entry.value && !entry.value.path && props.itemKey ? entry.value : null))
/** Menu en haut : à gauche, seulement la suite de la section ouverte (rien si elle n'a qu'un document). */
const sideEntries = computed(() => (!top.value ? nav.value : branch.value && readingOrder([branch.value]).length > 1 ? (branch.value.type === 'section' ? branch.value.children : [branch.value]) : []))
const searching = ref(false)
function onKey(e: KeyboardEvent) {
  const el = e.target as HTMLElement | null
  if ((e.key === 'k' && (e.metaKey || e.ctrlKey)) || (e.key === '/' && !el?.closest('input, textarea, select, [contenteditable=true]'))) {
    if (!site.value) return
    e.preventDefault()
    searching.value = true
  }
}
useEventListener('keydown', onKey)
const drawer = ref(false)
/** Copie : proposée par le portail, sauf dans l'aperçu de qui compose. */
const copying = ref(false)
const contributing = ref(false)
/** Petit écran : le tiroir montre toujours tout le menu. */
const narrow = useMediaQuery('(max-width: 899px)')
const drawerEl = ref<HTMLElement | null>(null)
const menuBtn = ref<HTMLElement | null>(null)
useLayer(drawer, () => { drawer.value = false }, { modal: true })
watch(drawer, async (v) => {
  await nextTick()
  if (v) drawerEl.value?.focus()
  else menuBtn.value?.focus({ preventScroll: true })
})
watch(() => route.fullPath, () => { drawer.value = false })

/** Première phrase du document, pour les moteurs de recherche. */
const summary = computed(() => {
  if (!site.value?.indexed || !doc.value?.html) return ''
  return (new DOMParser().parseFromString(doc.value.html, 'text/html').querySelector('p')?.textContent ?? '').replace(/\s+/g, ' ').trim().slice(0, 160)
})
const indexed = computed(() => !!site.value?.indexed && !site.value.draft && !failed.value)
/** Adresse de référence : celle du domaine quand le portail en a un, même lu à l'adresse habituelle. */
const canonical = computed(() => {
  if (!indexed.value || !site.value) return null
  const root = site.value.path.replace(/\/$/, '')
  const here = (!tiles.value && (entry.value?.path ?? entry.value?.index)) || site.value.path
  return (site.value.canonical ?? location.origin + root) + here.slice(root.length)
})
useHead(() => ({
  title: site.value ? [doc.value?.title || entry.value?.title, site.value.title].filter((x, i, a) => x && a.indexOf(x) === i).join(' · ') : t('portal.site.portal'),
  titleTemplate: (x?: string) => x ?? '',
  meta: [{ name: 'robots', content: indexed.value ? 'index, follow' : 'noindex, nofollow' }, { name: 'referrer', content: 'same-origin' }, ...(summary.value ? [{ name: 'description', content: summary.value }] : [])],
  link: canonical.value ? [{ rel: 'canonical', href: canonical.value }] : [],
  // Jamais sur l'écran d'entrée : une feuille de style pourrait en faire autre chose.
  style: site.value?.css && !refusal.value ? [{ key: 'portal-css', innerHTML: site.value.css }] : [],
}))
</script>

<template>
  <div class="psite" :class="{ topmenu: top && !refusal, bare: top && !sideEntries.length }">
    <PortalSiteGate v-if="refusal" :key="refusal" :refusal="refusal" :unlock="unlock" :address="gateAddress" @retry="load" />
    <template v-else>
      <a class="psite-skip" href="#psite-main" @click.prevent="scroller?.focus()">{{ t('portal.site.skip') }}</a>
      <!-- Petit écran : barre du haut et tiroir -->
      <header class="psite-bar">
        <button ref="menuBtn" type="button" class="psite-icbtn" :aria-label="t('portal.site.menu')" :aria-expanded="drawer" @click="drawer = true"><Menu :size="20" /></button>
        <NuxtLink v-if="site" :to="site.path" class="psite-name"><img v-if="site.logo" :src="site.logo" alt="" class="psite-logo" /><span v-else-if="site.icon" aria-hidden="true">{{ site.icon }}</span><span class="truncate">{{ site.title }}</span></NuxtLink>
        <button type="button" class="psite-icbtn" :aria-label="t('portal.site.searchIn')" @click="searching = true"><Search :size="18" /></button>
        <button type="button" class="psite-icbtn" :aria-label="t(dark ? 'portal.site.light' : 'portal.site.dark')" @click="toggleMode"><component :is="dark ? Sun : Moon" :size="18" /></button>
      </header>
      <!-- Menu en haut : grand écran seulement, le tiroir sert ailleurs -->
      <header v-if="top && site" class="psite-top sidebar">
        <NuxtLink :to="site.path" class="psite-name"><img v-if="site.logo" :src="site.logo" alt="" class="psite-logo" /><span v-else-if="site.icon" aria-hidden="true">{{ site.icon }}</span><span>{{ site.title }}</span></NuxtLink>
        <nav class="psite-tabs" :aria-label="t('portal.site.sections')"><NuxtLink v-for="e in nav" :key="e.key" :to="tabPath(e)" :class="{ on: branch?.key === e.key }" :aria-current="branch?.key === e.key ? 'true' : undefined">{{ e.title || t('docs.untitled') }}</NuxtLink></nav>
        <button type="button" class="psite-find" @click="searching = true"><Search :size="15" aria-hidden="true" /> {{ t('common.search') }} <UiKbd :keys="['mod', 'K']" /></button>
        <button v-if="site.contributions && !offline" type="button" class="psite-icbtn" :aria-label="t('portal.form.contribute')" @click="contributing = true"><MessageSquareText :size="17" /></button>
        <button v-if="site.copies" type="button" class="psite-icbtn" :aria-label="t('portal.keep.open')" @click="copying = true"><Download :size="17" /></button>
        <button type="button" class="psite-icbtn" :aria-label="t(dark ? 'portal.site.light' : 'portal.site.dark')" @click="toggleMode"><component :is="dark ? Sun : Moon" :size="17" /></button>
      </header>
      <Transition name="psite-fade"><div v-if="drawer" class="psite-shade" @click="drawer = false" /></Transition>
      <aside ref="drawerEl" class="psite-side sidebar" :class="{ open: drawer }" tabindex="-1" :aria-label="t('portal.site.menu')">
        <div class="psite-side-head">
          <NuxtLink v-if="site" :to="site.path" class="psite-name"><img v-if="site.logo" :src="site.logo" alt="" class="psite-logo" /><span v-else-if="site.icon" aria-hidden="true">{{ site.icon }}</span><span>{{ site.title }}</span></NuxtLink>
          <div v-else class="skeleton" style="height: 20px; width: 60%" />
          <button type="button" class="psite-icbtn psite-close" :aria-label="t('common.close')" @click="drawer = false"><X :size="20" /></button>
        </div>
        <button v-if="site" type="button" class="psite-find" @click="drawer = false; searching = true"><Search :size="15" aria-hidden="true" /> {{ t('common.search') }} <UiKbd :keys="['mod', 'K']" /></button>
        <nav class="psite-nav" :aria-label="t('portal.site.contents')">
          <PortalSiteTree v-if="site" :entries="narrow ? nav : sideEntries" :current="entry?.key ?? null" :open="open" @toggle="fold" @go="drawer = false" />
          <template v-else><div v-for="n in 6" :key="n" class="skeleton" :style="{ height: '16px', width: `${50 + (n * 17) % 40}%`, margin: '14px 10px' }" /></template>
        </nav>
        <div class="psite-side-foot" :class="{ copies: site?.copies || site?.contributions }">
          <button v-if="site?.contributions && !offline" type="button" class="psite-mode" data-testid="portal-contribute" @click="drawer = false; contributing = true"><MessageSquareText :size="15" /> {{ t('portal.form.contribute') }}</button>
          <button v-if="site?.copies" type="button" class="psite-mode" data-testid="portal-copy" @click="drawer = false; copying = true"><Download :size="15" /> {{ t('portal.keep.open') }}</button>
          <button type="button" class="psite-mode psite-light" @click="toggleMode"><component :is="dark ? Sun : Moon" :size="15" /> {{ t(dark ? 'portal.site.light' : 'portal.site.dark') }}</button>
        </div>
      </aside>

      <main id="psite-main" ref="scroller" class="psite-main" tabindex="-1" @scroll.passive="onScroll">
        <slot name="banner" />
        <p v-if="offline" class="psite-offline" role="status"><CloudOff :size="15" aria-hidden="true" /> {{ t('portal.keep.reading') }}</p>
        <div class="psite-cols">
          <article ref="article" class="psite-article" :class="{ wide }" @click="onLink">
            <template v-if="failed">
              <UiEmpty :icon="FileQuestion" :title="t(failed === 'missing' ? 'portal.site.docGone' : 'portal.site.failed')" :description="t(failed === 'missing' ? 'portal.site.docGoneHint' : 'portal.site.failedHint')">
                <UiButton v-if="failed === 'error'" :icon="RefreshCw" @click="show">{{ t('portal.site.retry') }}</UiButton>
                <UiButton v-else-if="site" :to="site.path">{{ t('portal.site.home') }}</UiButton>
              </UiEmpty>
            </template>
            <PortalSiteTiles v-else-if="tiles" :site="site!" @search="searching = true" />
            <PortalSiteSection v-else-if="sectionIndex" :section="sectionIndex" :tree="site?.tiles === 'tree'" />
            <UiEmpty v-else-if="site && !entry" :title="t('portal.site.empty')" :description="t('portal.site.emptyHint')" />
            <template v-else-if="doc">
              <header class="psite-head">
                <span v-if="doc.icon" class="psite-emoji" aria-hidden="true">{{ doc.icon }}</span>
                <h1>{{ entry?.title || doc.title || t('docs.untitled') }}</h1>
              </header>
              <details v-if="headings.length > 2" class="psite-toc-m" :open="tocOpen" @toggle="tocOpen = ($event.target as HTMLDetailsElement).open">
                <summary>{{ t('portal.site.onThisPage') }}</summary>
                <a v-for="h in headings" :key="h.id" :href="`#${h.id}`" :style="{ paddingLeft: `${h.level * 14}px` }" @click.prevent.stop="jump(h.id)">{{ h.text }}</a>
              </details>
              <PortalSiteContent :item="doc" :base="base" :offline="offline" class="psite-body" />
              <PortalSiteComments v-if="site?.comments && !offline" :key="doc.key" :base="base" :item-key="doc.key" />
              <nav v-if="around.prev || around.next" class="psite-around" :aria-label="t('portal.site.around')">
                <NuxtLink v-if="around.prev" :to="around.prev.path!" class="psite-step"><ArrowLeft :size="16" aria-hidden="true" /><span><small>{{ t('reader.previous') }}</small>{{ around.prev.title || t('docs.untitled') }}</span></NuxtLink>
                <NuxtLink v-if="around.next" :to="around.next.path!" class="psite-step next"><span><small>{{ t('reader.next') }}</small>{{ around.next.title || t('docs.untitled') }}</span><ArrowRight :size="16" aria-hidden="true" /></NuxtLink>
              </nav>
            </template>
            <div v-else class="psite-wait" aria-hidden="true"><div class="skeleton" style="height: 38px; width: 62%" /><div v-for="n in 5" :key="n" class="skeleton" :style="{ height: '15px', width: `${98 - (n * 13) % 34}%` }" /></div>
          </article>
          <aside v-if="headings.length > 2 && doc && !failed" class="psite-toc" :aria-label="t('portal.site.onThisPage')">
            <b>{{ t('portal.site.onThisPage') }}</b>
            <a v-for="h in headings" :key="h.id" :href="`#${h.id}`" :class="{ on: active === h.id }" :style="{ paddingLeft: `${h.level * 12}px` }" @click.prevent="jump(h.id)">{{ h.text }}</a>
          </aside>
          <footer v-if="site && (site.footer || site.credit || site.published_at)" class="psite-foot">
          <p v-if="site.footer">{{ site.footer }}</p>
          <p class="psite-fine">
            <span v-if="site.published_at">{{ t('portal.site.updated', { date: formatDate(site.published_at, { day: 'numeric', month: 'long', year: 'numeric' }) }) }}</span>
            <a v-if="site.credit" href="https://github.com/untypequicode/looty" target="_blank" rel="noopener noreferrer">{{ t('portal.site.credit') }}</a>
          </p>
          </footer>
        </div>
      </main>
      <PortalSiteCopy v-if="site && !site.draft && !offline" v-model:open="copying" :site="site" :base="base" />
      <UiDialog v-if="site?.contributions" v-model:open="contributing" :title="t('portal.form.contribute')" :width="520"><PortalSiteForm kind="contribution" :url="`${base}/contributions`" /></UiDialog>
      <PortalSiteSearch v-model:open="searching" :search="search" />
    </template>
  </div>
</template>

<style scoped>
.psite { position: fixed; inset: 0; display: grid; grid-template-columns: 296px minmax(0, 1fr); background: var(--bg); color: var(--text); }
.psite-skip { position: absolute; left: 12px; top: -60px; z-index: 40; padding: 10px 14px; border-radius: var(--r-sm); background: var(--accent); color: var(--text-on-accent); }
.psite-skip:focus { top: 12px; }

/* Menu */
.psite-side { display: flex; flex-direction: column; min-height: 0; background: var(--bg-sidebar); border-right: 1px solid var(--border); outline: none; }
.psite-side-head { display: flex; align-items: center; gap: 8px; padding: 24px 18px 18px 20px; }
.psite-name { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; color: var(--text); text-decoration: none; font-family: var(--font-display); font-size: 17px; font-weight: 600; line-height: 1.3; letter-spacing: -.01em; overflow-wrap: anywhere; border-radius: var(--r-sm); }
.psite-name:focus-visible, .psite-mode:focus-visible, .psite-icbtn:focus-visible, .psite-toc a:focus-visible, .psite-toc-m :is(a, summary):focus-visible, .psite-foot a:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.psite-logo { flex: none; max-width: 120px; height: 28px; object-fit: contain; }
.psite-nav { flex: 1; min-height: 0; overflow-y: auto; padding: 4px 10px 24px; overscroll-behavior: contain; }
.psite-side-foot { padding: 8px 10px calc(10px + var(--safe-bottom, 0px)); border-top: 1px solid var(--border); }
.psite-mode { display: flex; align-items: center; gap: 9px; width: 100%; min-height: 34px; padding: 0 10px; border-radius: var(--r-sm); color: var(--text-2); font-size: var(--fs-md); }
.psite-mode:hover { background: var(--bg-hover); color: var(--text); }
.psite-offline { display: flex; align-items: center; justify-content: center; gap: 8px; margin: 0; padding: 8px 18px; background: var(--orange-soft); font-size: var(--fs-md); }
.psite-offline svg { flex: none; }
.psite-icbtn { flex: none; width: 44px; height: 44px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-2); }
.psite-icbtn:hover { background: var(--bg-hover); color: var(--text); }
.psite-bar, .psite-close, .psite-shade { display: none; }

/* Recherche */
.psite-find { display: flex; align-items: center; gap: 9px; height: 36px; margin: 0 12px 12px; padding: 0 8px 0 11px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); color: var(--text-2); font-size: var(--fs-md); text-align: left; }
.psite-find:hover { background: var(--bg-hover); color: var(--text); }
.psite-find:focus-visible, .psite-tabs a:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.psite-find :deep(kbd), .psite-find :deep(.kbd) { margin-left: auto; }
.psite-top { display: none; }

/* Document */
.psite-main { min-width: 0; overflow-y: auto; outline: none; display: flex; flex-direction: column; }
.psite-cols { flex: 1 0 auto; display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: 1fr auto; padding: 0 40px; }
.psite-article { width: 100%; max-width: 720px; margin: 0 auto; padding: 64px 0 72px; min-width: 0; }
.psite-article.wide { max-width: 980px; }
.psite-head { margin-bottom: 28px; }
.psite-head h1 { margin: 0; font-family: var(--font-display); font-size: 36px; font-weight: 700; line-height: 1.16; letter-spacing: -.022em; text-wrap: balance; overflow-wrap: anywhere; }
.psite-emoji { display: block; margin-bottom: 12px; font-size: 40px; line-height: 1; }
.psite-wait { display: grid; gap: 14px; }
.psite-wait > :first-child { margin-bottom: 14px; }
.psite-toc { display: none; }
.psite-toc-m { margin: 0 0 28px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); font-size: var(--fs-lg); }
.psite-toc-m summary { padding: 11px 14px; font-weight: 600; cursor: pointer; border-radius: var(--r-md); }
.psite-toc-m a { display: block; margin: 0 14px; padding-top: 10px; padding-bottom: 10px; border-top: 1px solid var(--border); color: var(--text-2); text-decoration: none; overflow-wrap: anywhere; }
.psite-around { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 64px; padding-top: 24px; border-top: 1px solid var(--border); }
.psite-step { display: flex; align-items: center; gap: 12px; min-width: 0; padding: 14px 16px; border: 1px solid var(--border-strong); border-radius: var(--r-md); color: var(--text); text-decoration: none; background: var(--bg-card); transition: background var(--dur-fast) var(--ease); }
.psite-step:hover { background: var(--bg-card-hover); }
.psite-step:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.psite-step > svg { flex: none; color: var(--text-3); }
.psite-step span { min-width: 0; display: flex; flex-direction: column; gap: 2px; font-weight: 600; font-size: var(--fs-lg); line-height: 1.35; overflow-wrap: anywhere; }
.psite-step small { font-size: var(--fs-sm); font-weight: 400; color: var(--text-2); }
.psite-step.next { grid-column: 2; justify-content: flex-end; text-align: right; }
.psite-foot { grid-column: 1; width: 100%; max-width: 720px; margin: 0 auto; padding: 20px 0 calc(28px + var(--safe-bottom, 0px)); border-top: 1px solid var(--border); color: var(--text-2); font-size: var(--fs-md); }
.psite-cols:has(.psite-article.wide) .psite-foot { max-width: 980px; }
.psite-foot p { margin: 0; white-space: pre-line; overflow-wrap: anywhere; }
.psite-fine { display: flex; flex-wrap: wrap; gap: 4px 18px; font-size: var(--fs-sm); }
.psite-foot p + .psite-fine { margin-top: 10px; }
.psite-foot a { color: inherit; text-underline-offset: 3px; border-radius: var(--r-xs); }

@media (min-width: 1240px) {
  .psite-cols:not(:has(.psite-article.wide)) { grid-template-columns: minmax(0, 1fr) 216px; gap: 0 48px; }
  .psite-cols:has(.psite-article.wide) .psite-toc { display: none; }
  .psite-toc { grid-column: 2; grid-row: 1; display: flex; flex-direction: column; align-self: start; position: sticky; top: 0; max-height: 100dvh; overflow-y: auto; padding: 72px 4px 32px; font-size: var(--fs-md); }
  .psite-toc b { margin-bottom: 8px; font-family: var(--font-display); font-weight: 600; }
  .psite-toc a { padding-top: 5px; padding-bottom: 5px; color: var(--text-2); text-decoration: none; line-height: 1.4; border-radius: var(--r-xs); overflow-wrap: anywhere; }
  .psite-toc a:hover { color: var(--text); }
  .psite-toc a.on { color: var(--accent-text); font-weight: 600; }
  .psite-toc-m { display: none; }
}

@media (min-width: 900px) {
  .topmenu { grid-template-rows: auto minmax(0, 1fr); }
  .topmenu .psite-top { grid-column: 1 / -1; display: flex; align-items: center; gap: 20px; min-height: 60px; padding: 8px 14px 8px 20px; border-bottom: 1px solid var(--border); background: var(--bg-sidebar); }
  .topmenu .psite-top .psite-name { flex: 0 1 auto; max-width: 30%; }
  .psite-tabs { flex: 1; min-width: 0; display: flex; gap: 4px; overflow-x: auto; padding: 2px; }
  .psite-tabs a { flex: none; max-width: 240px; padding: 7px 12px; border-radius: var(--r-sm); color: var(--text-2); text-decoration: none; font-size: var(--fs-lg); font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .psite-tabs a:hover { background: var(--bg-hover); color: var(--text); }
  .psite-tabs a.on { background: var(--bg-selected); color: var(--text); font-weight: 600; }
  .topmenu .psite-top .psite-find { flex: none; margin: 0; min-width: 170px; }
  .topmenu .psite-side { padding-top: 18px; }
  .topmenu .psite-side :is(.psite-side-head, .psite-side-foot, .psite-find) { display: none; }
  .topmenu.bare { grid-template-columns: minmax(0, 1fr); }
  .topmenu.bare .psite-side { display: none; }
}
@media (max-width: 899px) {
  .psite { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
  .psite-bar { display: flex; align-items: center; gap: 4px; min-height: 52px; padding: var(--safe-top, 0px) 4px 0; border-bottom: 1px solid var(--border); background: var(--bg); }
  .psite-bar .psite-name { font-size: 15px; }
  .psite-bar .psite-logo { height: 24px; max-width: 96px; }
  .psite-shade { display: block; position: fixed; inset: 0; z-index: 30; background: var(--bg-overlay); }
  .psite-side { position: fixed; z-index: 31; inset: 0 auto 0 0; width: min(336px, 88vw); padding-top: var(--safe-top, 0px); border-right: 0; box-shadow: var(--shadow-lg); transform: translateX(-102%); visibility: hidden; transition: transform var(--dur) var(--ease-out), visibility 0s linear var(--dur); }
  .psite-side.open { transform: none; visibility: visible; transition: transform var(--dur) var(--ease-out); }
  .psite-side-head { padding: 12px 8px 10px 20px; }
  .psite-side-foot:not(.copies), .psite-light { display: none; }
  .psite-mode { min-height: 44px; }
  .psite-close { display: grid; }
  .psite-nav { padding-bottom: calc(24px + var(--safe-bottom, 0px)); }
  .psite-cols { padding: 0 18px; }
  .psite-article { padding: 32px 0 48px; }
}
@media (max-width: 639px) {
  .psite-head { margin-bottom: 20px; }
  .psite-head h1 { font-size: 28px; }
  .psite-emoji { font-size: 34px; }
  .psite-around { grid-template-columns: minmax(0, 1fr); margin-top: 48px; }
  .psite-step.next { grid-column: 1; }
}
.psite-fade-enter-active, .psite-fade-leave-active { transition: opacity var(--dur) var(--ease); }
.psite-fade-enter-from, .psite-fade-leave-to { opacity: 0; }
@media (prefers-reduced-motion: reduce) { .psite-side, .psite-side.open, .psite-fade-enter-active, .psite-fade-leave-active, .psite-step { transition: none; } }
@media print {
  .psite { position: static; display: block; }
  .psite-side, .psite-bar, .psite-top, .psite-toc, .psite-toc-m, .psite-around { display: none; }
  .psite-main { overflow: visible; }
}
</style>
