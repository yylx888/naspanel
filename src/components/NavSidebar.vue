<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import HostCard from '@/components/HostCard.vue'
import { usePanelStore } from '@/stores/panel'
import { isDesktop } from '@/services/bridge'

const route = useRoute()
const store = usePanelStore()

const nav = computed(() => [
  { to: '/store', label: '应用商店', icon: 'Grid', badge: 0 },
  { to: '/apps', label: '我的应用', icon: 'Box', badge: store.instances.length },
  { to: '/bundles', label: '套件', icon: 'Files', badge: 0 },
  { to: '/tunnel', label: '内网穿透', icon: 'Connection', badge: store.channels.length },
  { to: '/backup', label: '备份迁移', icon: 'FolderOpened', badge: 0 },
])

const appVersion = ref('')
onMounted(async () => {
  if (!isDesktop()) {
    appVersion.value = '0.1.0'
    return
  }
  try {
    const { getVersion } = await import('@tauri-apps/api/app')
    appVersion.value = await getVersion()
  } catch {
    appVersion.value = ''
  }
})

const bottom = [
  { to: '/settings', label: '设置', icon: 'Setting' },
  { to: '/about', label: '关于与更新', icon: 'InfoFilled' },
]

const isActive = (to: string) => route.path.startsWith(to)
</script>

<template>
  <aside class="nav">
    <div class="nav__group-title">工作台</div>

    <nav class="nav__list">
      <router-link
        v-for="item in nav"
        :key="item.to"
        :to="item.to"
        class="nav__item"
        :class="{ 'is-active': isActive(item.to) }"
      >
        <el-icon :size="17"><component :is="item.icon" /></el-icon>
        <span class="nav__label">{{ item.label }}</span>
        <span v-if="item.badge && item.badge > 0" class="nav__badge">{{ item.badge }}</span>
      </router-link>
    </nav>

    <div class="nav__spacer" />

    <div class="nav__lic" :class="{ 'nav__lic--plus': store.isPlus }">
      <div class="nav__lic-top">
        <span class="nav__lic-name">{{ store.isPlus ? 'Plus 会员' : '基础版' }}</span>
        <span v-if="store.isPlus" class="np-tag np-tag--plus">年费</span>
      </div>
      <div class="nav__lic-sub">
        {{ store.isPlus ? `模板更新至 ${store.license.plusUntil}` : '永久使用 · 基础模板库' }}
      </div>
      <button v-if="store.isPlus" class="nav__lic-btn" @click="$router.push('/subscription')">管理订阅</button>
      <button v-else class="nav__lic-btn nav__lic-btn--primary" @click="$router.push('/subscription')">
        升级 Plus
      </button>
    </div>

    <HostCard class="nav__host" />

    <nav class="nav__list nav__list--bottom">
      <router-link
        v-for="item in bottom"
        :key="item.to"
        :to="item.to"
        class="nav__item"
        :class="{ 'is-active': isActive(item.to) }"
      >
        <el-icon :size="17"><component :is="item.icon" /></el-icon>
        <span class="nav__label">{{ item.label }}</span>
      </router-link>
      <div v-if="appVersion" class="nav__ver">NasPanel v{{ appVersion }}</div>
    </nav>
  </aside>
</template>

<style scoped>
.nav {
  width: 196px;
  flex-shrink: 0;
  height: 100%;
  background: var(--np-bg-2);
  border-right: 1px solid var(--np-line);
  display: flex;
  flex-direction: column;
  padding: 12px 10px 12px;
  overflow: hidden;
}
.nav__group-title {
  font-size: var(--np-fs-xs);
  font-weight: 600;
  letter-spacing: 0.8px;
  color: var(--np-text-4);
  padding: 8px 10px 6px;
}

.nav__list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.nav__list--bottom {
  margin-top: auto;
  padding-top: 6px;
  border-top: 1px solid var(--np-line);
}

.nav__ver {
  padding: 10px 10px 2px;
  font-size: 11px;
  line-height: 1.4;
  color: var(--np-text-4);
  letter-spacing: 0.02em;
}

/* 导航项字号放大到 14px，小白更易读 */
.nav__item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  height: 40px;
  padding: 0 10px;
  border-radius: 8px;
  color: var(--np-text-3);
  font-size: var(--np-fs-lg);
  transition: background 0.15s ease, color 0.15s ease;
}
.nav__item:hover {
  background: var(--np-fill-b);
  color: var(--np-text-2);
}
.nav__item.is-active {
  background: linear-gradient(90deg, var(--np-primary-weak), transparent);
  color: var(--np-primary-text);
  font-weight: 500;
  box-shadow: inset 0 0 0 1px var(--np-primary-line);
}
.nav__item.is-active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 10px;
  bottom: 10px;
  width: 2px;
  border-radius: 0 2px 2px 0;
  background: var(--np-primary);
  box-shadow: 0 0 8px var(--np-primary);
}
.nav__label {
  flex: 1;
}
.nav__badge {
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 9px;
  background: var(--np-fill-c);
  color: var(--np-text-2);
  font-size: var(--np-fs-xs);
  font-weight: 600;
  display: flex;
  align-items: center;
  justify-content: center;
}
.is-active .nav__badge {
  background: var(--np-primary-weak);
  color: var(--np-primary-text);
}
.nav__list {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding-bottom: 4px;
}
.nav__spacer {
  flex: 1;
  min-height: 12px;
}

/* 授权卡 */
.nav__lic,
.nav__host,
.nav__bottom {
  flex-shrink: 0;
}
.nav__lic {
  margin: 0 0 8px;
  padding: 10px 11px;
  border-radius: 10px;
  border: 1px solid var(--np-line);
  background: var(--np-fill-a);
}
.nav__lic--plus {
  border-color: var(--np-plus-weak);
  background: linear-gradient(160deg, var(--np-plus-weak), transparent);
}
.nav__lic-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
.nav__lic-name {
  font-size: var(--np-fs-md);
  font-weight: 600;
  color: var(--np-text);
}
.nav__lic-sub {
  margin-top: 2px;
  font-size: var(--np-fs-xs);
  color: var(--np-text-3);
  line-height: 1.5;
}
.nav__lic-btn {
  margin-top: 8px;
  width: 100%;
  height: 26px;
  border-radius: 6px;
  border: 1px solid var(--np-line-strong);
  background: transparent;
  color: var(--np-text-2);
  font-size: var(--np-fs-sm);
  font-family: inherit;
  cursor: pointer;
  transition: all 0.15s ease;
}
.nav__lic-btn:hover {
  background: var(--np-fill-b);
  color: var(--np-text);
}
.nav__lic-btn--primary {
  border-color: transparent;
  background: linear-gradient(135deg, #3b82f6, #6366f1);
  color: var(--np-on-brand);
  box-shadow: 0 4px 14px rgba(59, 130, 246, 0.35);
}
.nav__host {
  margin-bottom: 8px;
}
</style>
