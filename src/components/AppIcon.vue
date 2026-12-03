<script setup lang="ts">
import { computed, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    text: string
    color: string
    size?: number
    /** 官方图标 URL；加载失败回退到首字母 */
    src?: string
  }>(),
  { size: 44 },
)

const failed = ref(false)
const useImg = computed(() => !!props.src && !failed.value)
watch(
  () => props.src,
  () => {
    failed.value = false
  },
)
</script>

<template>
  <div
    class="app-icon"
    :class="{ 'app-icon--img': useImg }"
    :style="{
      width: size + 'px',
      height: size + 'px',
      borderRadius: Math.round(size * 0.28) + 'px',
      fontSize: Math.round(size * 0.32) + 'px',
      background: useImg ? 'transparent' : `linear-gradient(145deg, ${color} 0%, ${color}9c 100%)`,
      boxShadow: useImg ? 'none' : `inset 0 0 0 1px rgba(255,255,255,0.16), 0 6px 18px ${color}40`,
    }"
  >
    <img
      v-if="src && !failed"
      class="app-icon__img"
      :src="src"
      alt=""
      loading="lazy"
      @error="failed = true"
    />
    <span v-else class="app-icon__text">{{ text }}</span>
  </div>
</template>

<style scoped>
.app-icon__img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}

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
