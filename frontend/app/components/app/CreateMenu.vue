<script setup lang="ts">
import { Plus } from 'lucide-vue-next'
import type { MenuItem } from '~/components/ui/Menu.vue'
import { useCreateActions } from '~/composables/useCreateActions'
import { useI18n } from '~/composables/useI18n'

const { t } = useI18n()
const open = ref(false)
const actions = useCreateActions()
const items = computed<MenuItem[]>(() => actions.value.flatMap((a) => {
  const item = { label: a.label, icon: a.icon, shortcut: a.shortcut, onSelect: a.run }
  return a.id === 'import' && actions.value.length > 1 ? [{ divider: true }, item] : [item]
}))
</script>

<template>
  <UiMenu v-if="items.length" v-model:open="open" :items="items" placement="bottom-end" :width="290">
    <UiTooltip :text="t('common.create')"><button class="sb-create" :aria-label="t('common.create')" aria-haspopup="menu" :aria-expanded="open"><Plus :size="16" /></button></UiTooltip>
  </UiMenu>
</template>

<style scoped>
.sb-create { flex: none; width: 32px; height: 32px; display: grid; place-items: center; border-radius: var(--r-md); background: var(--accent); color: var(--text-on-accent); transition: background var(--dur-fast) var(--ease); }
.sb-create:hover { background: var(--accent-hover); }
.sb-create:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
@media (pointer: coarse) { .sb-create { width: 38px; height: 38px; } }
</style>
