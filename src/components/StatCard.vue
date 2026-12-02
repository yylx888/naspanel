<script setup lang="ts">
withDefaults(
  defineProps<{
    label: string
    value: string | number
    sub?: string
    tone?: 'primary' | 'success' | 'warning' | 'danger' | 'neutral'
    icon?: string
  }>(),
  { tone: 'neutral', icon: 'Box', sub: '' },
)

const toneColor: Record<string, string> = {
  primary: 'var(--np-primary)',
  success: 'var(--np-success)',
  warning: 'var(--np-warning)',
  danger: 'var(--np-danger)',
  neutral: 'var(--np-text-4)',
}
</script>

<template>
  <div class="stat np-card">
    <span class="stat__bar" :style="{ background: toneColor[tone], boxShadow: `0 0 12px ${toneColor[tone]}` }" />
    <div class="stat__icon" :style="{ color: toneColor[tone], background: `color-mix(in srgb, ${toneColor[tone]} 14%, transparent)` }">
      <el-icon :size="16"><component :is="icon" /></el-icon>
    </div>
    <div class="stat__text">
      <div class="stat__label">{{ label }}</div>
      <div class="stat__value">{{ value }}</div>
      <div v-if="sub" class="stat__sub">{{ sub }}</div>
    </div>
    <el-icon :size="13" class="stat__arrow"><ArrowRight /></el-icon>
  </div>
</template>

<style scoped>
.stat {
  position: relative;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 14px 12px;
  overflow: hidden;
  min-width: 0;
}
.stat__bar {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  opacity: 0.9;
}
.stat__icon {
  width: 34px;
  height: 34px;
  border-radius: 9px;
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.stat__text {
  min-width: 0;
  flex: 1;
}
.stat__label {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  line-height: 1.3;
}
.stat__value {
  font-size: var(--np-fs-xl);
  font-weight: 650;
  line-height: 1.35;
  color: var(--np-text);
  letter-spacing: 0.3px;
}
.stat__sub {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.stat__arrow {
  color: var(--np-text-4);
  flex-shrink: 0;
}
</style>
