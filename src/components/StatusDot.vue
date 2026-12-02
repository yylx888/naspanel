<script setup lang="ts">
import type { AppState } from '@/types'

const props = withDefaults(
  defineProps<{ state: AppState; label?: boolean }>(),
  { label: false },
)

const text: Record<AppState, string> = {
  running: '运行中',
  stopped: '已停止',
  error: '异常',
}
</script>

<template>
  <span class="dot-wrap">
    <span class="dot" :class="`dot--${props.state}`" />
    <span v-if="label" class="dot-label" :class="`dot-label--${props.state}`">{{ text[props.state] }}</span>
  </span>
</template>

<style scoped>
.dot-wrap {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;
}
.dot--running {
  background: var(--np-success);
  box-shadow: 0 0 0 3px rgba(18, 161, 80, 0.14);
}
.dot--stopped {
  background: var(--np-text-4);
  box-shadow: 0 0 0 3px rgba(170, 178, 192, 0.16);
}
.dot--error {
  background: var(--np-danger);
  box-shadow: 0 0 0 3px rgba(229, 72, 77, 0.14);
}
.dot-label {
  font-size: var(--np-fs-sm);
  font-weight: 500;
}
.dot-label--running {
  color: var(--np-success);
}
.dot-label--stopped {
  color: var(--np-text-3);
}
.dot-label--error {
  color: var(--np-danger);
}
</style>
