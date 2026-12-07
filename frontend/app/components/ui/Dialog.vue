<script lang="ts">
import { ref } from 'vue'
const openDialogs = ref(0)
</script>

<script setup lang="ts">
import { X } from 'lucide-vue-next'
import { motion } from '~/composables/useMotion'
import { useLayer } from '~/composables/useLayer'
import { useBreakpoint } from '~/composables/useBreakpoint'

const open = defineModel<boolean>('open', { default: false })
const props = withDefaults(defineProps<{
  title?: string
  description?: string
  width?: number
  closable?: boolean
  /** Position haute (palette de commandes) plutôt que centrée. */
  top?: boolean
}>(), { width: 460, closable: true })
const emit = defineEmits<{ (e: 'close'): void }>()
const titleId = useId()

function close() {
  open.value = false
  emit('close')
}
useLayer(open, close, { modal: true })
const { isMobile } = useBreakpoint()
const panelMotion = computed(() => (isMobile.value && !props.top ? motion.sheet : motion.dialog))

// Modales imbriquées (ex. confirmation depuis un dialogue) : la dernière ouverte passe
// au-dessus ; le défilement de la page reste bloqué tant qu'une modale est ouverte.
const z = ref(900)
let counted = false
function track(v: boolean) {
  if (v && !counted) { counted = true; openDialogs.value++; z.value = 900 + openDialogs.value * 2 }
  else if (!v && counted) { counted = false; openDialogs.value-- }
  document.body.style.overflow = openDialogs.value > 0 ? 'hidden' : ''
}
watch(open, track, { immediate: true })
onBeforeUnmount(() => track(false))
</script>

<template>
  <Teleport to="body">
    <Transition :css="false" @enter="motion.overlay.onEnter" @leave="motion.overlay.onLeave">
      <div v-if="open" class="dialog-overlay" :style="{ zIndex: z }" @mousedown.self="closable && close()" />
    </Transition>
    <div v-if="open" class="dialog-wrap" :style="{ zIndex: z + 1 }" :class="{ top, mobile: isMobile && !top }" @mousedown.self="closable && close()">
      <Transition appear :css="false" @enter="panelMotion.onEnter" @leave="panelMotion.onLeave">
        <div class="dialog ui-float" :style="{ width: `${width}px` }" role="dialog" aria-modal="true" :aria-labelledby="title ? titleId : undefined">
          <header v-if="title || closable" class="dialog-header" :class="{ bare: !title }">
            <div class="dialog-heading">
              <h2 v-if="title" :id="titleId" class="dialog-title">{{ title }}</h2>
              <p v-if="description" class="dialog-desc">{{ description }}</p>
            </div>
            <UiButton v-if="closable" variant="ghost" size="sm" :icon="X" class="dialog-close" :aria-label="$t('common.close')" @click="close" />
          </header>
          <div class="dialog-body"><slot :close="close" /></div>
          <footer v-if="$slots.footer" class="dialog-footer"><slot name="footer" :close="close" /></footer>
        </div>
      </Transition>
    </div>
  </Teleport>
</template>

<style scoped>
.dialog-overlay {
  position: fixed;
  inset: 0;
  z-index: 900;
  background: var(--bg-overlay);
}
.dialog-wrap {
  position: fixed;
  inset: 0;
  z-index: 901;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
}
.dialog-wrap.top { align-items: flex-start; padding-top: 12vh; }
.dialog {
  max-width: 100%;
  max-height: calc(100vh - 32px);
  display: flex;
  flex-direction: column;
  background: var(--bg-elevated);
  border-radius: var(--r-lg);
  box-shadow: var(--shadow-lg);
  overflow: hidden;
}
/* Famille menu / popover / dialogue : surface --bg-elevated, anneau et ombre --shadow-lg
   (l'ombre porte l'anneau dans chaque thème). Classes stables : .dialog, .dialog-header,
   .dialog-title, .dialog-desc, .dialog-body, .dialog-footer, .dialog-close. */
.dialog-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 12px 4px 20px;
}
.dialog-header.bare { padding-bottom: 0; }
.dialog-heading { min-width: 0; padding-top: 2px; }
.dialog-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 600;
  line-height: 1.3;
  letter-spacing: -0.012em;
  text-wrap: balance;
}
.dialog-desc { margin: 4px 0 0; color: var(--text-2); font-size: var(--fs-md); line-height: 1.5; }
.dialog-close { flex: none; }
.dialog-body { padding: 12px 20px 20px; overflow: auto; }
.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--border);
  background: var(--bg-panel);
}
.dialog-wrap.mobile { align-items: flex-end; padding: 0; }
.dialog-wrap.mobile .dialog {
  width: 100% !important;
  border-radius: var(--r-xl) var(--r-xl) 0 0;
  max-height: 92vh;
  padding-bottom: var(--safe-bottom);
}
</style>
