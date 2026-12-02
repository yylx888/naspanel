<script setup lang="ts">
import { isDesktop } from '@/services/bridge'

/** 自定义标题栏：Tauri 里关掉系统装饰后用它拖窗与最小化/关闭 */
async function win(action: 'min' | 'max' | 'close') {
  if (!isDesktop()) return
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  const w = getCurrentWindow()
  if (action === 'min') await w.minimize()
  if (action === 'max') await w.toggleMaximize()
  if (action === 'close') await w.close()
}
</script>

<template>
  <header class="tb" data-tauri-drag-region>
    <div class="tb__brand" data-tauri-drag-region>
      <div class="tb__logo">N</div>
      <span class="tb__name">NasPanel</span>
      <span class="tb__dot" />
      <span class="tb__ver">v0.1 内测</span>
    </div>

    <div class="tb__drag" data-tauri-drag-region />

    <div v-if="isDesktop()" class="tb__win">
      <button class="tb__btn" title="最小化" @click="win('min')">
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M2 5h6" stroke="currentColor" stroke-width="1.2" /></svg>
      </button>
      <button class="tb__btn" title="最大化" @click="win('max')">
        <svg width="10" height="10" viewBox="0 0 10 10"><rect x="2" y="2" width="6" height="6" fill="none" stroke="currentColor" stroke-width="1.2" /></svg>
      </button>
      <button class="tb__btn tb__btn--close" title="关闭" @click="win('close')">
        <svg width="10" height="10" viewBox="0 0 10 10"><path d="M2.5 2.5l5 5M7.5 2.5l-5 5" stroke="currentColor" stroke-width="1.2" /></svg>
      </button>
    </div>
  </header>
</template>

<style scoped>
.tb {
  height: 40px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 6px 0 14px;
  background: var(--np-titlebar);
  border-bottom: 1px solid var(--np-line);
  user-select: none;
}
.tb__brand {
  display: flex;
  align-items: center;
  gap: 8px;
}
.tb__logo {
  width: 20px;
  height: 20px;
  border-radius: 6px;
  background: linear-gradient(135deg, #3b82f6, #7c5cff);
  color: var(--np-on-brand);
  font-size: var(--np-fs-sm);
  font-weight: 700;
  display: flex;
  align-items: center;
  justify-content: center;
  box-shadow: 0 0 16px rgba(59, 130, 246, 0.45);
}
.tb__name {
  font-size: var(--np-fs-sm);
  font-weight: 600;
  letter-spacing: 0.3px;
  color: var(--np-text-2);
}
.tb__dot {
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: var(--np-text-4);
}
.tb__ver {
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
}
.tb__drag {
  flex: 1;
  height: 100%;
}
.tb__win {
  display: flex;
  align-items: center;
  gap: 2px;
}
.tb__btn {
  width: 38px;
  height: 28px;
  border: none;
  background: transparent;
  border-radius: 6px;
  color: var(--np-text-3);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}
.tb__btn:hover {
  background: var(--np-fill-b);
  color: var(--np-text);
}
.tb__btn--close:hover {
  background: var(--np-danger);
  color: var(--np-on-brand);
}
</style>
