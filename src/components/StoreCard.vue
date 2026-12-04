<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import type { AppDef } from '@/types'

defineProps<{ app: AppDef; installed: boolean }>()
const emit = defineEmits<{ (e: 'open', app: AppDef): void }>()
</script>

<template>
  <article
    class="sc np-card np-card--hover"
    :class="{ 'is-installed': installed }"
    role="button"
    tabindex="0"
    :aria-label="`${app.name}，${app.category}，${installed ? '已部署' : '未部署'}，查看详情`"
    @click="emit('open', app)"
    @keydown.enter.prevent="emit('open', app)"
    @keydown.space.prevent="emit('open', app)"
  >
    <span class="sc__glow" :style="{ background: app.color }" />
    <AppIcon :text="app.iconText" :color="app.color" :size="48" :src="app.icon" class="sc__icon" />
    <div class="sc__name">{{ app.name }}</div>
    <div class="sc__meta">
      {{ app.category }}{{ app.version ? ` · v${app.version}` : '' }}
      <span v-if="(app.score ?? 0) > 0" class="sc__score">热度 {{ app.score }}</span>
    </div>
    <span class="np-pill" :class="{ 'np-pill--on': installed }">
      {{ installed ? '已部署' : '未部署' }}
    </span>
    <span
      v-if="app.containers && app.containers.length > 1"
      class="sc__multi"
      :title="app.containers.map((c) => `${c.name}: ${c.ports.map((p) => p.container).join(',') || '无端口'}`).join(' | ')"
    >
      含 {{ app.containers.length }} 个容器
    </span>
    <span v-if="app.tier === 'plus'" class="sc__plus">PLUS</span>
    <span v-else-if="app.origin === 'community' && !app.verified" class="sc__flag">社区模板</span>
    <span v-else-if="app.verified" class="sc__flag sc__flag--ok">已验证</span>
  </article>
</template>

<style scoped>
.sc {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 7px;
  padding: 18px 12px 14px;
  cursor: pointer;
  overflow: hidden;
  min-height: 164px;
}
/* 卡片底部的应用色辉光，鼠标悬停时出现 */
.sc__glow {
  position: absolute;
  left: 50%;
  top: -46px;
  width: 120px;
  height: 90px;
  transform: translateX(-50%);
  filter: blur(34px);
  opacity: 0;
  transition: opacity 0.25s ease;
  pointer-events: none;
}
.sc:focus-visible .sc__glow {
  opacity: 0.45;
}
.sc:hover .sc__glow {
  opacity: 0.45;
}
.sc__icon {
  position: relative;
  z-index: 1;
  transition: transform 0.22s cubic-bezier(0.2, 0.8, 0.2, 1);
}
.sc:hover .sc__icon {
  transform: translateY(-2px) scale(1.04);
}
.sc__name {
  position: relative;
  z-index: 1;
  margin-top: 4px;
  font-size: var(--np-fs-md);
  font-weight: 600;
  letter-spacing: 0.01em;
  color: var(--np-text);
  text-align: center;
  line-height: 1.35;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sc__meta {
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  line-height: 1.4;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 100%;
}
.np-pill {
  margin-top: 6px;
}
.sc__score {
  margin-left: 4px;
  font-size: 10px;
  color: var(--np-text-3);
}

.sc__multi {
  position: absolute;
  left: 8px;
  top: 8px;
  z-index: 2;
  font-size: 10px;
  line-height: 1;
  padding: 3px 5px;
  border-radius: 999px;
  color: var(--np-text-2);
  background: var(--np-fill-2);
  border: 1px solid var(--np-line);
}

.sc__plus {
  position: absolute;
  top: 8px;
  right: 8px;
  font-size: var(--np-fs-xs);
  letter-spacing: 0.6px;
  font-weight: 700;
  color: var(--np-plus);
  background: var(--np-plus-weak);
  border-radius: 4px;
  padding: 1px 4px;
}
.sc__flag {
  position: absolute;
  top: 10px;
  right: 10px;
  padding: 1px 7px;
  border-radius: 999px;
  font-size: 11px;
  color: var(--np-text-3);
  background: var(--np-surface-2);
  border: 1px solid var(--np-line);
}
.sc__flag--ok {
  color: var(--np-success);
  border-color: color-mix(in srgb, var(--np-success) 40%, transparent);
}
</style>
