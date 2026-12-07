<script setup lang="ts">
import { confirmState } from '~/composables/useConfirm'

const typed = ref('')
const open = computed({
  get: () => !!confirmState.value,
  set: (v) => { if (!v) answer(false) },
})
watch(confirmState, (s) => (typed.value = s?.prompt?.initial ?? ''))
watch(typed, (v) => { if (confirmState.value?.prompt) confirmState.value.value = v })
const canConfirm = computed(() => confirmState.value?.prompt ? !!typed.value.trim() : !confirmState.value?.typeToConfirm || typed.value.trim() === confirmState.value.typeToConfirm)

function answer(v: boolean) {
  const s = confirmState.value
  confirmState.value = null
  s?.resolve(v)
}
</script>

<template>
  <UiDialog v-model:open="open" :title="confirmState?.title" :width="420">
    <p v-if="confirmState?.message" class="confirm-msg">{{ confirmState.message }}</p>
    <UiInput v-if="confirmState?.prompt" v-model="typed" autofocus :placeholder="confirmState.prompt.placeholder" :maxlength="confirmState.prompt.maxlength ?? 100" @keydown.enter="canConfirm && answer(true)" />
    <template v-if="confirmState?.typeToConfirm">
      <label class="field-label confirm-field">{{ $t('common.typeToConfirm', { text: confirmState.typeToConfirm }) }}</label>
      <UiInput v-model="typed" autofocus @keydown.enter="canConfirm && answer(true)" />
    </template>
    <template #footer>
      <UiButton variant="ghost" @click="answer(false)">{{ $t('common.cancel') }}</UiButton>
      <UiButton :variant="confirmState?.danger ? 'danger' : 'primary'" :disabled="!canConfirm" :autofocus="!confirmState?.prompt" @click="answer(true)">
        {{ confirmState?.confirmLabel || $t('common.confirm') }}
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
/* Classes stables : .confirm-msg, .confirm-field (le reste vient de UiDialog). */
.confirm-msg { white-space: pre-line; margin: 0 0 12px; color: var(--text-2); line-height: 1.55; text-wrap: pretty; }
.confirm-msg:last-child { margin-bottom: 0; }
.confirm-field { display: block; margin: 4px 0 6px; font-size: var(--fs-sm); font-weight: 500; color: var(--text-2); }
.confirm-field code { font-family: var(--font-mono); color: var(--text); }
</style>
