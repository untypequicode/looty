<script setup lang="ts">
import { SHAPE_KINDS, shapePath, type ShapeKind } from '~/slides/shapes'
import { useI18n } from '~/composables/useI18n'

/** Choix d'une forme de la bibliothèque (triangle, étoile, bulle, flèches pleines…) : une grille de boutons, au clavier comme à la souris. */
const open = defineModel<boolean>('open', { default: false })
const emit = defineEmits<{ (e: 'pick', kind: ShapeKind): void }>()
const { t } = useI18n()
function pick(k: ShapeKind) { emit('pick', k); open.value = false }
</script>

<template>
  <UiDialog v-model:open="open" :title="t('slides.shapes.title')" :width="460">
    <div class="sp-grid" role="group" :aria-label="t('slides.shapes.list')">
      <button v-for="k in SHAPE_KINDS" :key="k" type="button" class="sp-item" :title="t(`slides.shapes.kind.${k}`)" :aria-label="t(`slides.shapes.kind.${k}`)" :data-shape="k" @click="pick(k)">
        <svg viewBox="0 0 44 44" width="32" height="32" aria-hidden="true"><g transform="translate(4 4)"><path :d="shapePath(k, 36, 36)" /></g></svg>
        <span class="sp-name">{{ t(`slides.shapes.kind.${k}`) }}</span>
      </button>
    </div>
  </UiDialog>
</template>

<style scoped>
.sp-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); gap: 6px; }
.sp-item { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 10px 6px 8px; border-radius: var(--r-sm); color: var(--text-2); }
.sp-item svg path { fill: currentColor; stroke: none; }
.sp-item:hover { background: var(--bg-hover); color: var(--text); }
.sp-item:focus-visible { background: var(--bg-hover); color: var(--text); outline: 2px solid var(--border-focus); outline-offset: -2px; }
.sp-name { font-size: var(--fs-xs); line-height: 1.2; text-align: center; color: var(--text-2); }
</style>
