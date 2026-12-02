<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { Refresh, Search } from '@element-plus/icons-vue'
import { usePanelStore } from '@/stores/panel'

const store = usePanelStore()
const router = useRouter()
const searchRef = ref<HTMLInputElement | null>(null)
const tasks = computed(() => store.tasks)

function onKey(ev: KeyboardEvent) {
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'k') {
    ev.preventDefault()
    const el = (searchRef.value as unknown as { focus?: () => void }) ?? null
    el?.focus?.()
  }
}

onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => window.removeEventListener('keydown', onKey))

function onSearch() {
  if (router.currentRoute.value.path !== '/store') router.push('/store')
}

function goUpdates() {
  store.appsFilter = 'update'
  if (router.currentRoute.value.path !== '/apps') router.push('/apps')
}
</script>

<template>
  <header class="bar">
    <div class="bar__host">
      <span class="bar__dot" />
      <span class="bar__host-name">极空间</span>
      <span class="bar__host-sep">·</span>
      <span class="bar__host-state">{{ store.connected ? '在线' : '离线' }}</span>
      <span class="bar__ip np-mono">{{ store.nas.ip }}:{{ store.nas.sshPort }}</span>
    </div>

    <div class="bar__search">
      <el-icon :size="14" class="bar__search-icon"><Search /></el-icon>
      <input
        ref="searchRef"
        v-model="store.keyword"
        class="bar__search-input"
        placeholder="搜索模板、应用…"
        @input="onSearch"
      />
      <kbd class="bar__kbd">Ctrl K</kbd>
    </div>

    <div class="bar__actions">
      <button
        v-if="store.updatableCount > 0"
        class="bar__btn bar__btn--update"
        @click="goUpdates"
      >
        <el-icon :size="14"><Download /></el-icon>
        <span>{{ store.updatableCount }} 个更新</span>
      </button>
      <button class="bar__btn" @click="store.openTasks()">
        <el-icon :size="14"><List /></el-icon>
        <span>部署队列</span>
        <span v-if="store.unreadTaskCount" class="bar__badge">{{ store.unreadTaskCount }}</span>
      </button>
      <button class="bar__btn" @click="store.checkUpdates()">
        <el-icon :size="14"><Refresh /></el-icon>
        <span>检查更新</span>
      </button>
      <span class="bar__sync">
        <el-icon :size="13"><CircleCheck /></el-icon>
        已同步
      </span>
      <button class="bar__btn bar__btn--icon" :title="store.theme === 'dark' ? '切换到浅色' : '切换到深色'" @click="store.toggleTheme()">
        <el-icon :size="15">
          <Sunny v-if="store.theme === 'dark'" />
          <Moon v-else />
        </el-icon>
      </button>
    </div>
  </header>
</template>

<style scoped>
.bar {
  height: 54px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 0 18px;
  background: var(--np-bg-2);
  border-bottom: 1px solid var(--np-line);
}

/* 主机状态 */
.bar__host {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 10px;
  border-radius: 8px;
  background: var(--np-fill-b);
  border: 1px solid var(--np-line);
  font-size: var(--np-fs-sm);
  white-space: nowrap;
}
.bar__dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--np-success);
  box-shadow: 0 0 8px rgba(34, 197, 94, 0.8);
}
.bar__host-name {
  color: var(--np-text);
  font-weight: 500;
}
.bar__host-sep {
  color: var(--np-text-4);
}
.bar__host-state {
  color: var(--np-success-text);
}
.bar__ip {
  color: var(--np-text-4);
  font-size: var(--np-fs-xs);
}

/* 搜索 */
.bar__search {
  flex: 1;
  max-width: 420px;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 32px;
  padding: 0 10px;
  border-radius: 8px;
  background: var(--np-fill-a);
  border: 1px solid var(--np-line);
  transition: border-color 0.15s ease, background 0.15s ease;
}
.bar__search:focus-within {
  border-color: var(--np-primary-line);
  background: rgba(59, 130, 246, 0.06);
}
.bar__search-icon {
  color: var(--np-text-4);
}
.bar__search-input {
  flex: 1;
  border: none;
  outline: none;
  background: transparent;
  color: var(--np-text);
  font-size: var(--np-fs-sm);
  font-family: inherit;
}
.bar__search-input::placeholder {
  color: var(--np-text-4);
}
.bar__kbd {
  font-family: inherit;
  font-size: var(--np-fs-xs);
  color: var(--np-text-4);
  border: 1px solid var(--np-line);
  border-radius: 4px;
  padding: 0 4px;
  line-height: 15px;
}

/* 右侧操作 */
.bar__actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 8px;
}
.bar__btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 10px;
  border-radius: 8px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
  color: var(--np-text-2);
  font-size: var(--np-fs-sm);
  font-family: inherit;
  cursor: pointer;
  transition: all 0.15s ease;
}
.bar__btn:hover {
  background: var(--np-fill-c);
  color: var(--np-text);
}
.bar__badge {
  min-width: 16px;
  height: 16px;
  padding: 0 4px;
  border-radius: 8px;
  background: var(--np-primary);
  color: var(--np-on-brand);
  font-size: var(--np-fs-xs);
  font-weight: 600;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.bar__sync {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: var(--np-fs-xs);
  color: var(--np-success-text);
  padding-left: 4px;
}
.bar__btn--icon {
  width: 30px;
  padding: 0;
  justify-content: center;
}
/* 有更新时的提醒按钮：橙色描边 + 呼吸点 */
.bar__btn--update {
  border-color: var(--np-warning-weak);
  color: var(--np-warning-text);
  background: var(--np-warning-weak);
}
.bar__btn--update:hover {
  background: var(--np-warning-weak);
  color: var(--np-warning-text);
  border-color: var(--np-warning);
}
</style>
