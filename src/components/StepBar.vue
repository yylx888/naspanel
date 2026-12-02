<script setup lang="ts">
defineProps<{ steps: string[]; current: number }>()
const emit = defineEmits<{ (e: 'select', index: number): void }>()
</script>

<template>
  <div class="steps">
    <div
      v-for="(s, i) in steps"
      :key="i"
      class="step"
      :class="{ 'is-active': i === current, 'is-done': i < current }"
      @click="i < current && emit('select', i)"
    >
      <div class="step__num">
        <el-icon v-if="i < current" :size="12"><Check /></el-icon>
        <template v-else>{{ i + 1 }}</template>
      </div>
      <span class="step__label">{{ s }}</span>
      <div v-if="i < steps.length - 1" class="step__line" />
    </div>
  </div>
</template>

<style scoped>
.steps {
  display: flex;
  align-items: center;
  gap: 0;
}
.step {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: default;
}
.step:not(:last-child) {
  flex: 1;
}
.step.is-done {
  cursor: pointer;
}
.step__num {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--np-fs-sm);
  font-weight: 600;
  background: var(--np-fill-b);
  color: var(--np-text-3);
  transition: all 0.2s ease;
}
.step__label {
  font-size: var(--np-fs-md);
  color: var(--np-text-3);
  white-space: nowrap;
}
.step.is-active .step__num {
  background: var(--np-primary);
  color: var(--np-on-brand);
  box-shadow: 0 0 0 4px var(--np-primary-weak);
}
.step.is-active .step__label {
  color: var(--np-text);
  font-weight: 600;
}
.step.is-done .step__num {
  background: var(--np-success-weak);
  color: var(--np-success);
}
.step.is-done .step__label {
  color: var(--np-text-2);
}
.step__line {
  flex: 1;
  height: 1px;
  background: var(--np-line-strong);
  margin: 0 12px;
  min-width: 24px;
}
</style>
