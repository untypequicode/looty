<script setup lang="ts">
import { Info } from 'lucide-vue-next'
import { useDemo } from '~/composables/useDemo'
import { useI18n } from '~/composables/useI18n'

// Entoure une fonction indisponible dans la démo : lisible mais inactive, avec une barre d'information au-dessus (`when` : seulement si vrai).
const props = withDefaults(defineProps<{ when?: boolean }>(), { when: true })
const { isDemo } = useDemo()
const { t } = useI18n()
</script>

<template>
  <div v-if="isDemo && props.when" class="demo-lock">
    <div class="demo-lock-note" role="status"><Info :size="15" aria-hidden="true" /><span>{{ t('demo.unavailable') }}</span></div>
    <div class="demo-lock-body" inert aria-disabled="true"><slot /></div>
  </div>
  <slot v-else />
</template>

<style scoped>
.demo-lock-note {
  display: flex; align-items: center; gap: 8px; margin-bottom: 12px; padding: 10px 16px; border-radius: var(--r-md);
  background: var(--bg-card); border: 1px solid var(--border); color: var(--text-2); font-size: var(--fs-sm);
}
.demo-lock-note svg { flex: none; }
.demo-lock-body { opacity: .75; user-select: none; }
</style>
