<script setup lang="ts">
withDefaults(
  defineProps<{
    text: string
    color: string
    size?: number
  }>(),
  { size: 44 },
)
</script>

<template>
  <div
    class="app-icon"
    :style="{
      width: size + 'px',
      height: size + 'px',
      borderRadius: Math.round(size * 0.28) + 'px',
      fontSize: Math.round(size * 0.32) + 'px',
      background: `linear-gradient(145deg, ${color} 0%, ${color}9c 100%)`,
      boxShadow: `inset 0 0 0 1px rgba(255,255,255,0.16), 0 6px 18px ${color}40`,
    }"
  >
    <span class="app-icon__text">{{ text }}</span>
  </div>
</template>

<style scoped>
.app-icon {
  position: relative;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--np-on-brand);
  font-weight: 650;
  letter-spacing: 0.4px;
  user-select: none;
  overflow: hidden;
}
/* 顶部高光，模拟参考图里的玻璃质感 */
.app-icon::after {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(180deg, rgba(255, 255, 255, 0.28), rgba(255, 255, 255, 0) 55%);
  pointer-events: none;
}
.app-icon__text {
  position: relative;
  z-index: 1;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
}
</style>
