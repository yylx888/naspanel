<script setup lang="ts">
defineProps<{ title: string; subtitle?: string }>()
</script>

<template>
  <div class="ph">
    <div class="ph__text">
      <h1 class="np-h1">{{ title }}</h1>
      <p v-if="subtitle" class="np-sub">{{ subtitle }}</p>
    </div>
    <div class="ph__actions">
      <slot name="actions" />
    </div>
  </div>
</template>

<style scoped>
.ph {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 18px;
}
.ph__actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
</style>
