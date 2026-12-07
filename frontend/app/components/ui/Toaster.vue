<script setup lang="ts">
import { CheckCircle2, AlertCircle, Info, X } from 'lucide-vue-next'
import gsap from 'gsap'
import { useToasts } from '~/composables/useToast'

const { toasts, dismissToast } = useToasts()
const icons = { success: CheckCircle2, error: AlertCircle, info: Info }
const reduced = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches

function onEnter(el: Element, done: () => void) {
  if (reduced()) return done()
  gsap.fromTo(el, { opacity: 0, y: 12 }, { opacity: 1, y: 0, duration: 0.24, ease: 'power3.out', onComplete: done })
}
function onLeave(el: Element, done: () => void) {
  if (reduced()) return done()
  gsap.to(el, { opacity: 0, y: 6, duration: 0.16, ease: 'power2.in', onComplete: done })
}
</script>

<template>
  <Teleport to="body">
    <TransitionGroup tag="div" class="toaster" :css="false" @enter="onEnter" @leave="onLeave">
      <div v-for="t in toasts" :key="t.id" class="toast ui-float" :class="t.kind" :role="t.kind === 'error' ? 'alert' : 'status'">
        <component :is="icons[t.kind]" :size="16" class="toast-icon" />
        <span class="toast-msg">{{ t.message }}</span>
        <button v-if="t.action" class="toast-action" @click="t.action.run(); dismissToast(t.id)">{{ t.action.label }}</button>
        <button class="toast-close" :aria-label="$t('common.close')" @click="dismissToast(t.id)"><X :size="14" /></button>
      </div>
    </TransitionGroup>
  </Teleport>
</template>

<style scoped>
/* Classes stables : .toaster, .toast (.success, .error, .info), .toast-icon, .toast-msg,
   .toast-action, .toast-close. */
.toaster {
  position: fixed;
  right: 16px;
  bottom: calc(16px + var(--safe-bottom));
  z-index: 2000;
  display: flex;
  flex-direction: column;
  gap: 8px;
  align-items: flex-end;
  pointer-events: none;
}
.toast {
  pointer-events: auto;
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 260px;
  max-width: 420px;
  min-height: 44px;
  padding: 8px 8px 8px 14px;
  background: var(--bg-elevated);
  color: var(--text);
  border-radius: var(--r-md);
  box-shadow: var(--shadow-lg);
  font-size: var(--fs-md);
}
.toast-icon { flex: none; color: var(--text-2); }
.toast.success .toast-icon { color: var(--green); }
.toast.error .toast-icon { color: var(--red); }
.toast-msg { flex: 1; line-height: 1.4; text-wrap: pretty; }
.toast-action {
  flex: none;
  height: 26px;
  padding: 0 9px;
  border-radius: var(--r-sm);
  color: var(--accent-text);
  font-size: var(--fs-sm);
  font-weight: 600;
}
.toast-action:hover { background: var(--accent-soft); }
.toast-close { flex: none; color: var(--text-2); display: grid; place-items: center; width: 26px; height: 26px; border-radius: var(--r-sm); }
.toast-close:hover { background: var(--bg-hover); color: var(--text); }
.toast-action:focus-visible,
.toast-close:focus-visible { outline-offset: 0; }
@media (max-width: 639px) {
  .toaster { left: 12px; right: 12px; align-items: stretch; bottom: calc(72px + var(--safe-bottom)); }
  .toast { max-width: none; }
}
</style>
