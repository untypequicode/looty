<script setup lang="ts">
import { useI18n } from '~/composables/useI18n'

/** Commentaires validés d'un document, et de quoi en laisser un. */
const props = defineProps<{ base: string; itemKey: string }>()
const { t, formatDate } = useI18n()
const url = computed(() => `${props.base}/items/${encodeURIComponent(props.itemKey)}/comments`)
const list = ref<{ author: string; body: string; at: string }[]>([])
const writing = ref(false)
onMounted(async () => {
  const r = await fetch(url.value, { credentials: 'same-origin' }).catch(() => null)
  if (r?.ok) list.value = await r.json()
})
</script>

<template>
  <section class="sc" data-testid="portal-comment-list">
    <h2>{{ list.length ? t('portal.form.count', { count: list.length }) : t('portal.form.comments') }}</h2>
    <ol v-if="list.length">
      <li v-for="(c, i) in list" :key="i"><p class="sc-who"><b>{{ c.author || t('portal.messages.anonymous') }}</b> <time :datetime="c.at">{{ formatDate(c.at, { day: 'numeric', month: 'long', year: 'numeric' }) }}</time></p><p class="sc-body">{{ c.body }}</p></li>
    </ol>
    <PortalSiteForm v-if="writing" kind="comment" :url="url" />
    <UiButton v-else @click="writing = true">{{ t('portal.form.write') }}</UiButton>
  </section>
</template>

<style scoped>
.sc { margin-top: 56px; padding-top: 24px; border-top: 1px solid var(--border); }
.sc h2 { margin: 0 0 16px; font-family: var(--font-display); font-size: 20px; font-weight: 600; }
.sc ol { list-style: none; margin: 0 0 24px; padding: 0; }
.sc li + li { margin-top: 20px; }
.sc p { margin: 0; overflow-wrap: anywhere; }
.sc-who time { margin-left: 6px; color: var(--text-2); font-size: var(--fs-sm); }
.sc .sc-body { margin-top: 3px; font-size: 16px; line-height: 1.6; white-space: pre-line; }
</style>
