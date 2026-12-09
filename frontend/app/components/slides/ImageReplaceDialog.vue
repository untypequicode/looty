<script setup lang="ts">
import { inject, ref } from 'vue'
import { Upload } from 'lucide-vue-next'
import { useI18n } from '~/composables/useI18n'
import { withShare } from '~/utils/uploadContext'

/**
 * « Remplacer l'image » (#502) : choisit parmi les images déjà jointes à cette présentation (fichiers de la
 * page) ou en envoie une nouvelle. Le fichier précédent n'est pas supprimé ; recadrage, masque et
 * filtres restent sur l'élément.
 */
const open = defineModel<boolean>('open', { default: false })
defineProps<{ candidates: { src: string; name: string }[]; current: string }>()
const emit = defineEmits<{ (e: 'pick', v: { src: string; name: string }): void; (e: 'upload', f: File): void }>()
const { t } = useI18n()
const fileEl = ref<HTMLInputElement | null>(null)
const shareToken = inject<string | null>('uploadShare', null)
function onFile(e: Event) {
  const input = e.target as HTMLInputElement
  const f = input.files?.[0]
  input.value = ''
  if (f && f.type.startsWith('image/')) { emit('upload', f); open.value = false }
}
function pick(c: { src: string; name: string }) { emit('pick', c); open.value = false }
</script>

<template>
  <UiDialog v-model:open="open" :title="t('slides.imageEdit.replaceTitle')" :width="560">
    <div class="rd">
      <p class="hint">{{ t('slides.imageEdit.replaceHint') }}</p>
      <ul v-if="candidates.length" class="grid" :aria-label="t('slides.imageEdit.pageFiles')">
        <li v-for="c in candidates" :key="c.src">
          <button type="button" class="tile" :data-replace-src="c.src" :aria-pressed="c.src === current" :class="{ on: c.src === current }" @click="pick(c)">
            <img :src="withShare(c.src, shareToken)" alt="" loading="lazy" draggable="false" />
            <span class="name">{{ c.name }}</span>
          </button>
        </li>
      </ul>
      <p v-else class="hint">{{ t('slides.imageEdit.noOtherFiles') }}</p>
      <div class="actions">
        <UiButton :icon="Upload" data-replace-upload @click="fileEl?.click()">{{ t('slides.imageEdit.upload') }}</UiButton>
        <input ref="fileEl" type="file" accept="image/*" hidden data-replace-file @change="onFile" />
      </div>
    </div>
  </UiDialog>
</template>

<style scoped>
.rd { display: flex; flex-direction: column; gap: 12px; }
.hint { margin: 0; font-size: var(--fs-sm); color: var(--text-2); }
.grid { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); gap: 8px; max-height: min(44vh, 340px); overflow-y: auto; }
.tile { width: 100%; display: flex; flex-direction: column; gap: 4px; padding: 6px; border-radius: var(--r-sm); border: 1px solid var(--border); background: var(--bg-input); color: var(--text); text-align: left; }
.tile:hover { background: var(--bg-hover); }
.tile.on { border-color: var(--accent); background: var(--bg-selected); }
.tile:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 1px; }
.tile img { width: 100%; height: 72px; object-fit: contain; display: block; }
.name { font-size: var(--fs-xs); color: var(--text-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.actions { display: flex; gap: 8px; }
</style>
