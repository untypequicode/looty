<script setup lang="ts">
/**
 * Un flux vidéo d'appel, toujours muet : la voix et le son d'un partage sont joués à part (useCall, CallBar), donc
 * passer en vignette ou épingler quelqu'un ne coupe jamais le son.
 */
const props = defineProps<{ stream: MediaStream | null; mirror?: boolean; contain?: boolean }>()
const el = ref<HTMLVideoElement | null>(null)
watchEffect(() => {
  const v = el.value
  if (!v) return
  if (v.srcObject !== props.stream) v.srcObject = props.stream
  if (props.stream) v.play().catch(() => { /* geste requis : reprise au prochain clic */ })
})
onBeforeUnmount(() => { if (el.value) el.value.srcObject = null })

/** Image dans l'image du navigateur : la vidéo reste visible hors de Looty. */
async function togglePip() {
  try {
    if (document.pictureInPictureElement) await document.exitPictureInPicture()
    else await el.value?.requestPictureInPicture()
  } catch { /* non disponible pour ce flux */ }
}
defineExpose({ togglePip })
</script>

<template>
  <video ref="el" autoplay playsinline muted class="cv" :class="{ mirror, contain }" />
</template>

<style scoped>
.cv { width: 100%; height: 100%; display: block; object-fit: cover; }
.cv.contain { object-fit: contain; }
.cv.mirror { transform: scaleX(-1); }
</style>
