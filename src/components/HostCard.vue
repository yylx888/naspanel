<script setup lang="ts">
import { computed } from 'vue'
import { usePanelStore } from '@/stores/panel'

const store = usePanelStore()

const bars = computed(() => [
  { label: 'CPU', value: store.host.cpu, pct: store.host.cpu, color: 'var(--np-primary)' },
  { label: '内存', value: store.host.mem, pct: store.host.mem, color: 'var(--np-success)' },
  { label: '系统盘', value: store.host.disk, pct: store.host.disk, color: 'var(--np-warning)' },
])
</script>

<template>
  <div class="host">
    <div class="host__head">
      <span class="host__title">当前主机</span>
      <span class="host__state">
        <i />
        在线
      </span>
    </div>

    <div class="host__docker">
      <span>Docker</span>
      <b>{{ store.host.docker }}</b>
    </div>

    <div v-for="b in bars" :key="b.label" class="host__row">
      <span class="host__label">{{ b.label }}</span>
      <span class="host__bar">
        <i :style="{ width: b.pct + '%', background: b.color }" />
      </span>
      <b class="host__val">{{ b.value }}%</b>
    </div>
  </div>
</template>

<style scoped>
.host {
  padding: 10px 11px;
  border-radius: 10px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
}
.host__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 7px;
}
.host__title {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  font-weight: 500;
}
.host__state {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: var(--np-fs-xs);
  color: var(--np-success-text);
}
.host__state i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--np-success);
  box-shadow: 0 0 6px var(--np-success);
}
.host__docker {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  padding: 3px 0;
}
.host__docker b {
  font-weight: 500;
  color: var(--np-text-2);
  font-family: 'Cascadia Mono', Consolas, monospace;
  font-size: var(--np-fs-xs);
}
.host__row {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 3px 0;
}
.host__label {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  width: 40px;
  flex-shrink: 0;
  white-space: nowrap;
}
.host__bar {
  flex: 1;
  height: 3px;
  border-radius: 2px;
  background: var(--np-fill-c);
  overflow: hidden;
}
.host__bar i {
  display: block;
  height: 100%;
  border-radius: 2px;
  transition: width 0.4s ease;
}
.host__val {
  font-size: var(--np-fs-xs);
  font-weight: 500;
  color: var(--np-text-2);
  width: 38px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
</style>
