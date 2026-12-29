<script setup lang="ts">
import { Check, ImagePlus, List, ListTree, PanelLeft, PanelTop, X } from 'lucide-vue-next'
import { useDebounceFn } from '@vueuse/core'
import type { PortalLook, PortalNode } from '~/composables/usePortal'
import { ACCENTS, ACCENT_SWATCH, AVAILABLE_THEMES } from '~/utils/appearance'
import { THEME_PREVIEW, type PreviewColours } from '~/utils/themePreview'
import { flattenPortal } from '~/utils/portalTree'
import { useI18n } from '~/composables/useI18n'

/** Apparence guidée du portail : thème, couleur, logo, page d'accueil, pied de page. */
const props = defineProps<{ look: PortalLook; nodes: PortalNode[]; canEdit: boolean; logoUrl: string | null; cssAllowed: boolean; saveCss: (css: string) => Promise<unknown> }>()
const emit = defineEmits<{ change: [look: PortalLook]; logo: [file: File]; removeLogo: [] }>()
const { t } = useI18n()
const vars = (c: PreviewColours) => ({ '--p-bg': c[0], '--p-side': c[1], '--p-card': c[2], '--p-text': c[3], '--p-accent': c[4] })
const swatch = (id: string) => (id === 'theme' ? THEME_PREVIEW[props.look.theme as keyof typeof THEME_PREVIEW]?.light[4] : ACCENT_SWATCH[id as keyof typeof ACCENT_SWATCH])
const set = (patch: Partial<PortalLook>) => { if (props.canEdit) emit('change', { ...props.look, ...patch }) }

const footer = ref(props.look.footer)
const typing = ref(false)
watch(() => props.look.footer, (v) => { if (!typing.value) footer.value = v })
const saveFooter = useDebounceFn(() => { set({ footer: footer.value }) }, 600)

// Feuille de style : enregistrée à la demande, car le serveur peut la refuser.
const css = ref(props.look.css)
const savingCss = ref(false)
watch(() => props.look.css, (v, old) => { if (css.value === old) css.value = v })
async function onCss() {
  savingCss.value = true
  try { await props.saveCss(css.value) } catch { /* le message du serveur est déjà affiché ; le texte reste, à corriger */ } finally { savingCss.value = false }
}

const pages = computed(() => flattenPortal(props.nodes).filter((n) => n.kind === 'page' && n.target_id && !n.hidden))
const home = computed({
  get: () => (props.look.home === 'page' && props.look.home_page ? props.look.home_page : props.look.home === 'tiles' ? 'tiles' : 'first'),
  set: (v) => set(v === 'first' || v === 'tiles' ? { home: v, home_page: null } : { home: 'page', home_page: v }),
})
const file = ref<HTMLInputElement | null>(null)
function onFile(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0]
  if (f) emit('logo', f)
  if (file.value) file.value.value = ''
}
</script>

<template>
  <div class="lk">
    <section>
      <h2>{{ t('portal.look.theme') }}</h2>
      <p>{{ t('portal.look.themeHint') }}</p>
      <div class="lk-themes" role="radiogroup" :aria-label="t('portal.look.theme')">
        <button v-for="id in AVAILABLE_THEMES" :key="id" type="button" class="lk-theme" role="radio" :aria-checked="look.theme === id" :class="{ on: look.theme === id }" :disabled="!canEdit" @click="set({ theme: id })">
          <span class="pv"><span v-for="m in (['light', 'dark'] as const)" :key="m" class="half" :style="vars(THEME_PREVIEW[id][m])"><b class="pv-side" /><span class="pv-doc"><i class="pv-h" /><i class="pv-l" /><i class="pv-l short" /><i class="pv-a" /></span></span></span>
          <span class="lk-name">{{ t(`appearance.themes.${id}`) }}</span>
        </button>
      </div>
      <div class="lk-accents" role="radiogroup" :aria-label="t('appearance.accentTitle')">
        <button v-for="id in ACCENTS" :key="id" type="button" class="lk-acc" role="radio" :aria-checked="look.accent === id" :class="{ on: look.accent === id }" :disabled="!canEdit" @click="set({ accent: id })">
          <span class="dot" :style="{ background: swatch(id) }" />{{ t(`appearance.accents.${id}`) }}<Check v-if="look.accent === id" :size="13" aria-hidden="true" />
        </button>
      </div>
    </section>
    <section>
      <h2>{{ t('portal.look.logo') }}</h2>
      <p>{{ t('portal.look.logoHint') }}</p>
      <div class="lk-logo">
        <span v-if="logoUrl" class="lk-img"><img :src="logoUrl" :alt="t('portal.look.logo')" /></span>
        <UiButton v-if="canEdit" :icon="ImagePlus" @click="file?.click()">{{ t(logoUrl ? 'portal.look.logoChange' : 'portal.look.logoAdd') }}</UiButton>
        <UiButton v-if="canEdit && logoUrl" variant="ghost" :icon="X" @click="emit('removeLogo')">{{ t('portal.look.logoRemove') }}</UiButton>
        <input ref="file" type="file" accept="image/png,image/jpeg,image/webp,image/gif,image/svg+xml" hidden @change="onFile" />
      </div>
    </section>
    <section>
      <h2>{{ t('portal.look.menu') }}</h2>
      <p>{{ t('portal.look.menuHint') }}</p>
      <div class="lk-accents" role="radiogroup" :aria-label="t('portal.look.menu')" style="margin-top: 0">
        <button v-for="m in (['left', 'top'] as const)" :key="m" type="button" class="lk-acc lk-menu" role="radio" :aria-checked="look.menu === m" :class="{ on: look.menu === m }" :disabled="!canEdit" @click="set({ menu: m })"><component :is="m === 'left' ? PanelLeft : PanelTop" :size="16" aria-hidden="true" />{{ t(`portal.look.menus.${m}`) }}</button>
      </div>
    </section>
    <section>
      <h2><label for="pz-home">{{ t('portal.look.home') }}</label></h2>
      <p>{{ t('portal.look.homeHint') }}</p>
      <select id="pz-home" v-model="home" class="lk-select" :disabled="!canEdit">
        <option value="first">{{ t('portal.look.homeFirst') }}</option>
        <option value="tiles">{{ t('portal.look.homeTiles') }}</option>
        <option v-for="p in pages" :key="p.id" :value="p.target_id">{{ p.title || p.source_title || t('docs.untitled') }}</option>
      </select>
      <template v-if="look.home === 'tiles'">
        <h3 class="lk-sub">{{ t('portal.look.tiles') }}</h3>
        <p>{{ t('portal.look.tilesHint') }}</p>
        <div class="lk-accents" role="radiogroup" :aria-label="t('portal.look.tiles')" style="margin-top: 0">
          <button v-for="m in (['flat', 'tree'] as const)" :key="m" type="button" class="lk-acc lk-menu" role="radio" :aria-checked="(look.tiles ?? 'flat') === m" :class="{ on: (look.tiles ?? 'flat') === m }" :disabled="!canEdit" @click="set({ tiles: m })"><component :is="m === 'flat' ? List : ListTree" :size="16" aria-hidden="true" />{{ t(`portal.look.tilesKinds.${m}`) }}</button>
        </div>
      </template>
    </section>
    <section>
      <h2><label for="pz-foot">{{ t('portal.look.footer') }}</label></h2>
      <p>{{ t('portal.look.footerHint') }}</p>
      <textarea id="pz-foot" v-model="footer" class="lk-area" rows="3" maxlength="500" :disabled="!canEdit" :placeholder="t('portal.look.footerPlaceholder')" @focus="typing = true" @blur="typing = false" @input="saveFooter" />
      <label class="lk-line"><UiSwitch :model-value="look.credit" :disabled="!canEdit" :label="t('portal.look.credit')" @update:model-value="(v: boolean) => set({ credit: v })" />{{ t('portal.look.credit') }}</label>
    </section>
    <section v-if="cssAllowed">
      <h2><label for="pz-css">{{ t('portal.look.css') }}</label></h2>
      <p>{{ t('portal.look.cssHint') }}</p>
      <textarea id="pz-css" v-model="css" class="lk-area lk-code" rows="8" maxlength="20000" spellcheck="false" autocapitalize="off" autocomplete="off" :disabled="!canEdit" placeholder=".psite { --accent: teal; }&#10;.psite-head h1 { text-transform: uppercase; }" data-testid="portal-css" />
      <UiButton v-if="canEdit" class="lk-save" :disabled="css === look.css" :loading="savingCss" @click="onCss">{{ t('common.save') }}</UiButton>
    </section>
  </div>
</template>

<style scoped>
.lk-sub { margin: 18px 0 2px; font-size: var(--fs-md); font-weight: 600; }
.lk { display: flex; flex-direction: column; gap: 36px; }
.lk h2 { margin: 0; font-size: 15px; font-weight: 600; }
.lk p { margin: 2px 0 12px; color: var(--text-2); }
.lk-themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 10px; }
.lk-theme { padding: 6px 6px 8px; border-radius: var(--r-md); background: var(--bg-card); box-shadow: 0 0 0 1px var(--border); text-align: left; }
.lk-theme:hover:not(:disabled):not(.on) { box-shadow: 0 0 0 1px var(--border-strong); }
.lk-theme.on, .lk-acc.on { box-shadow: 0 0 0 2px var(--accent); }
.lk-theme:focus-visible, .lk-acc:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); }
.lk-name { display: block; margin: 8px 2px 0; font-size: var(--fs-sm); font-weight: 500; }
.pv { display: grid; grid-template-columns: 1fr 1fr; height: 56px; border-radius: var(--r-sm); overflow: hidden; box-shadow: inset 0 0 0 1px var(--border); }
.half { display: grid; grid-template-columns: 30% 1fr; background: var(--p-bg); }
.pv-side { background: var(--p-side); }
.pv-doc { display: grid; align-content: center; gap: 4px; padding: 0 6px; }
.pv-doc i { height: 3px; border-radius: 2px; background: var(--p-text); opacity: .45; }
.pv-doc .pv-h { width: 70%; height: 5px; opacity: .9; }
.pv-doc .short { width: 60%; }
.pv-doc .pv-a { width: 40%; background: var(--p-accent); opacity: 1; }
.lk-accents { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 14px; }
.lk-acc { display: inline-flex; align-items: center; gap: 7px; min-height: 32px; padding: 0 11px 0 7px; border-radius: var(--r-full); box-shadow: 0 0 0 1px var(--border-strong); font-size: var(--fs-sm); color: var(--text); }
.lk-menu { padding-left: 11px; min-height: 36px; font-size: var(--fs-md); }
.dot { width: 18px; height: 18px; border-radius: 50%; box-shadow: inset 0 0 0 1px var(--border); }
.lk-logo { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
.lk-img { display: grid; place-items: center; height: 56px; padding: 8px 14px; border: 1px solid var(--border); border-radius: var(--r-md); background: var(--bg-card); }
.lk-img img { display: block; max-width: 180px; max-height: 38px; object-fit: contain; }
.lk-select, .lk-area { width: 100%; max-width: 460px; border: 1px solid var(--border-strong); border-radius: var(--r-sm); background: var(--bg-input); color: var(--text); font: inherit; font-size: var(--fs-lg); }
.lk-select { height: 36px; padding: 0 10px; }
.lk-area { display: block; padding: 9px 11px; line-height: 1.5; resize: vertical; }
.lk-select:focus-visible, .lk-area:focus-visible { outline: none; border-color: var(--border-focus); box-shadow: 0 0 0 3px var(--accent-soft); }
.lk-area.lk-code { max-width: 640px; font-family: var(--font-mono, monospace); font-size: var(--fs-md); white-space: pre; overflow-x: auto; }
.lk-save { margin-top: 10px; }
.lk-line { display: flex; align-items: center; gap: 10px; margin-top: 14px; width: fit-content; }
@media (pointer: coarse) { .lk-select { height: 44px; font-size: 16px; } .lk-area { font-size: 16px; } .lk-acc { min-height: 40px; } }
</style>
