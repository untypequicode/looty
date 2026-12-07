<template>
  <div class="default-layout"><slot /></div>
</template>

<style scoped>
.default-layout { min-height: calc(100dvh - var(--demo-banner-h, 0px)); background: var(--bg); color: var(--text); }
</style>
