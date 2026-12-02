<script setup lang="ts">
withDefaults(defineProps<{ title: string; desc?: string }>(), { desc: '' })
</script>

<template>
  <div class="empty">
    <div class="empty__art">
      <el-icon :size="26"><component :is="'Box'" /></el-icon>
    </div>
    <p class="empty__title">{{ title }}</p>
    <p v-if="desc" class="empty__desc">{{ desc }}</p>
    <div class="empty__action"><slot /></div>
  </div>
</template>

<style scoped>
.empty {
  padding: 56px 20px;
  text-align: center;
}
.empty__art {
  width: 54px;
  height: 54px;
  margin: 0 auto 14px;
  border-radius: 15px;
  background: var(--np-fill-a);
  border: 1px solid var(--np-line);
  color: var(--np-text-4);
  display: flex;
  align-items: center;
  justify-content: center;
}
.empty__title {
  margin: 0;
  font-size: var(--np-fs-md);
  font-weight: 500;
  color: var(--np-text-2);
}
.empty__desc {
  margin: 4px 0 0;
  font-size: var(--np-fs-sm);
  color: var(--np-text-3);
}
.empty__action {
  margin-top: 14px;
}
</style>
