<script setup lang="ts">
import { NodeViewWrapper, nodeViewProps } from '@tiptap/vue-3'
import { ExternalLink, Play, Trash2 } from 'lucide-vue-next'
import { resolveEmbed } from '~/editor/embeds'
import { externalOnClick, hostOf } from '~/editor/visitorMode'

/** Intégration iframe (YouTube, Figma, Loom...) limitée aux fournisseurs autorisés. */
const props = defineProps(nodeViewProps)
const info = computed(() => resolveEmbed(props.node.attrs.src))
/** Portail : rien n'est demandé au fournisseur avant un clic. */
const asked = ref(false)
</script>

<template>
  <NodeViewWrapper class="emb" :class="{ selected }" data-drag-handle>
    <div v-if="info" class="emb-frame" :style="{ aspectRatio: info.ratio }">
      <div v-if="externalOnClick && !asked" class="emb-ask">
        <UiButton :icon="Play" @click="asked = true">{{ $t('portal.external.load', { name: info.provider }) }}</UiButton>
        <span>{{ $t('portal.external.hint', { host: hostOf(info.embedUrl) }) }}</span>
      </div>
      <iframe
        v-else
        :src="info.embedUrl"
        :title="info.provider"
        loading="lazy"
        allowfullscreen
        referrerpolicy="strict-origin-when-cross-origin"
        sandbox="allow-scripts allow-same-origin allow-popups allow-presentation allow-forms"
        allow="fullscreen; picture-in-picture; clipboard-write"
      />
    </div>
    <div class="emb-bar" contenteditable="false">
      <span class="emb-provider">{{ info?.provider ?? $t('embeds.link') }}</span>
      <a :href="node.attrs.src" target="_blank" rel="noopener noreferrer" class="emb-url truncate">{{ node.attrs.src }}</a>
      <a :href="node.attrs.src" target="_blank" rel="noopener noreferrer" class="emb-btn"><ExternalLink :size="13" /></a>
      <button v-if="editor.isEditable" class="emb-btn" @click="deleteNode()"><Trash2 :size="13" /></button>
    </div>
  </NodeViewWrapper>
</template>

<style scoped>
.emb { margin: 1em 0; border-radius: var(--r-lg); overflow: hidden; background: var(--bg-column); box-shadow: var(--shadow-card); }
.emb.selected { box-shadow: 0 0 0 1.5px var(--border-focus); }
.emb-frame { width: 100%; background: #000; }
.emb-ask { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; padding: 16px; background: var(--bg-card); color: var(--text-2); font-size: var(--fs-md); line-height: 1.4; text-align: center; }
.emb-frame iframe { width: 100%; height: 100%; border: 0; display: block; }
.emb-bar { display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 6px 0 12px; font-size: var(--fs-sm); }
.emb-provider { font-weight: 600; flex: none; }
.emb-url { color: var(--text-2); font-family: var(--font-mono); font-size: var(--fs-xs); flex: 1; min-width: 0; }
.emb-btn { width: 26px; height: 26px; display: grid; place-items: center; border-radius: var(--r-sm); color: var(--text-2); }
.emb-btn:hover { background: var(--bg-hover); color: var(--text); }
.emb-btn:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--border-focus); color: var(--text); }
</style>
