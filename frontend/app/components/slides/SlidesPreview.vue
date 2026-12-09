<script setup lang="ts">
import { Presentation } from 'lucide-vue-next'
import { useQuery } from '@tanstack/vue-query'
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { api } from '~/composables/api'
import { previewSrc } from '~/slides/preview'

/**
 * Aperçu de la première diapositive d'une présentation dans une liste de pages ou de résultats (issue #549).
 * Image inerte (le SVG enregistré avec la page, jamais injecté dans le DOM), chargée seulement quand
 * l'élément approche de la zone visible. Le cadre garde sa proportion 16:9 avant, pendant et sans
 * aperçu (présentation vide, jamais ouverte, hors ligne) : l'icône de présentation le remplace, sans
 * décalage de la mise en page. `version` (date de mise à jour de la page) renouvelle l'aperçu quand la page change.
 */
const props = defineProps<{ wsId: string; pageId: string; version?: string | null; margin?: number }>()
const el = ref<HTMLElement | null>(null)
const near = ref(false)
let io: IntersectionObserver | null = null
onMounted(() => {
  if (typeof IntersectionObserver === 'undefined') { near.value = true; return }
  io = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting)) { near.value = true; io?.disconnect() }
  }, { rootMargin: `${props.margin ?? 200}px 0px` })
  if (el.value) io.observe(el.value)
})
onBeforeUnmount(() => io?.disconnect())

const { data } = useQuery({
  queryKey: computed(() => ['ws', props.wsId, 'slides-preview', props.pageId, props.version ?? '']),
  queryFn: () => api<{ svg: string | null }>(`/api/workspaces/${props.wsId}/pages/${props.pageId}/slides-preview`, { silent: true }),
  enabled: computed(() => near.value && !!props.wsId),
  staleTime: 5 * 60_000,
  retry: false,
})
const src = computed(() => previewSrc(data.value?.svg))
</script>

<template>
  <span ref="el" class="sp" :data-state="src ? 'image' : 'empty'">
    <img v-if="src" :src="src" alt="" draggable="false" decoding="async" />
    <Presentation v-else class="sp-icon" :size="22" :stroke-width="1.3" aria-hidden="true" />
  </span>
</template>

<style scoped>
.sp { display: grid; place-items: center; width: 100%; aspect-ratio: 16 / 9; overflow: hidden; border-radius: var(--r-sm); background: var(--bg-hover); border: 1px solid var(--border); color: var(--text); }
.sp img { width: 100%; height: 100%; object-fit: contain; display: block; pointer-events: none; user-select: none; }
.sp-icon { opacity: 0.7; }
</style>
