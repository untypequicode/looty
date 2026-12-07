<script setup lang="ts">
const model = defineModel<boolean>({ default: false })
defineProps<{ disabled?: boolean; label?: string }>()
</script>

<template>
  <button
    type="button"
    role="switch"
    class="switch"
    :class="{ on: model }"
    :aria-checked="model"
    :aria-label="label"
    :disabled="disabled"
    @click="model = !model"
  >
    <span class="knob" />
  </button>
</template>

<style scoped>
/* Classes stables : .switch (.on), .knob. Éteint : piste neutre cerclée, pastille --text-2 ;
   allumé : piste accent, pastille --text-on-accent. */
.switch {
  position: relative;
  width: 30px;
  height: 18px;
  flex: none;
  border-radius: var(--r-full);
  background: var(--bg-active);
  box-shadow: inset 0 0 0 1px var(--border-strong);
  transition: background var(--dur) var(--ease), box-shadow var(--dur) var(--ease);
}
.switch:hover:not(:disabled):not(.on) { box-shadow: inset 0 0 0 1px var(--text-4); }
.switch.on { background: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
.switch.on:hover:not(:disabled) { background: var(--accent-hover); }
.switch:focus-visible { outline: 2px solid var(--border-focus); outline-offset: 2px; }
.switch:disabled { opacity: 0.5; cursor: not-allowed; }
.knob {
  position: absolute;
  top: 3px;
  left: 3px;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: var(--text-2);
  box-shadow: var(--shadow-sm);
  transition: transform var(--dur) var(--ease-out), background var(--dur) var(--ease);
}
.switch.on .knob { transform: translateX(12px); background: var(--text-on-accent); }
@media (prefers-reduced-motion: reduce) {
  .switch, .knob { transition: none; }
}
</style>
