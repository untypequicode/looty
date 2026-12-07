<script setup lang="ts">
const props = withDefaults(defineProps<{
  name?: string | null
  src?: string | null
  size?: number
  online?: boolean
  ring?: boolean
}>(), { size: 20 })

// Teintes du thème (jamais de couleur en dur) : l'avatar suit chaque thème et mode,
// le texte reste en --text sur un fond teinté, donc lisible partout.
const HUES = ['--accent', '--green', '--orange', '--red', '--blue', '--viz-teal', '--yellow', '--viz-blue', '--viz-orange']
const hue = computed(() => {
  const n = props.name || '?'
  let h = 0
  for (let i = 0; i < n.length; i++) h = (h * 31 + n.charCodeAt(i)) >>> 0
  return `var(${HUES[h % HUES.length]!})`
})
const initials = computed(() => {
  const parts = (props.name || '?').trim().split(/\s+/)
  return ((parts[0]?.[0] ?? '?') + (parts.length > 1 ? parts[parts.length - 1]![0] : '')).toUpperCase()
})
const failed = ref(false)
watch(() => props.src, () => (failed.value = false))
const hasImg = computed(() => !!props.src && !failed.value)
</script>

<template>
  <span
    class="avatar"
    :class="{ ring, img: hasImg }"
    :style="{ width: `${size}px`, height: `${size}px`, fontSize: `${Math.max(8, Math.round(size * 0.42))}px`, '--av-hue': hue }"
    :title="name || undefined"
  >
    <img v-if="hasImg" :src="src!" :alt="name || ''" @error="failed = true" />
    <span v-else class="avatar-initials">{{ size >= 22 ? initials : initials[0] }}</span>
    <span v-if="online" class="dot" :style="{ width: `${Math.max(6, size * 0.32)}px`, height: `${Math.max(6, size * 0.32)}px` }" />
  </span>
</template>

<style scoped>
/* Classes stables : .avatar (.ring, .img), .avatar-initials, .dot (en ligne). */
.avatar {
  position: relative;
  flex: none;
  display: inline-grid;
  place-items: center;
  border-radius: 50%;
  background: color-mix(in srgb, var(--av-hue) 30%, var(--bg-elevated));
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--av-hue) 45%, transparent);
  color: var(--text);
  font-weight: 600;
  letter-spacing: 0;
  line-height: 1;
  user-select: none;
}
.avatar.img { background: var(--bg-hover); box-shadow: none; }
.avatar.ring { box-shadow: 0 0 0 2px var(--bg), inset 0 0 0 1px color-mix(in srgb, var(--av-hue) 45%, transparent); }
.avatar.img.ring { box-shadow: 0 0 0 2px var(--bg); }
.avatar img { width: 100%; height: 100%; border-radius: 50%; object-fit: cover; }
.dot {
  position: absolute;
  right: -1px;
  bottom: -1px;
  border-radius: 50%;
  background: var(--green);
  box-shadow: 0 0 0 2px var(--bg-sidebar);
}
</style>
