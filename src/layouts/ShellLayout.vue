<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
import { ElMessage, ElNotification } from 'element-plus'
import { useRouter } from 'vue-router'
import NavSidebar from '@/components/NavSidebar.vue'
import TopBar from '@/components/TopBar.vue'
import TitleBar from '@/components/TitleBar.vue'
import TaskDialog from '@/components/TaskDialog.vue'
import { usePanelStore } from '@/stores/panel'

const store = usePanelStore()
const router = useRouter()

/** 启动时静默检查更新：有新版只提示，不强制、不打断 */
async function checkAppUpdate() {
  if (!(window as any).__TAURI_INTERNALS__) return
  try {
    const last = Number(localStorage.getItem('np-last-update-check') || 0)
    if (Date.now() - last < 6 * 3600 * 1000) return
    const { check } = await import('@tauri-apps/plugin-updater')
    const up = await check()
    localStorage.setItem('np-last-update-check', String(Date.now()))
    if (up?.available) {
      ElNotification({
        title: `发现新版本 ${up.version}`,
        message: '可一键下载并安装，安装完自动重启',
        type: 'info',
        duration: 12000,
        onClick: () => router.push('/about'),
      })
    }
  } catch {
    /* 网络失败不打扰用户 */
  }
}
let timer: number | undefined

/** 启动时先对齐授权，再问一次仓库有没有新模板；之后每 30 分钟一次 */
async function syncOnStart() {
  await store.refreshLicense()
  if (!store.licenseInfo) return
  const changed = await store.autoSyncRepo()
  if (changed > 0) {
    ElMessage.success(`应用商店已更新：新增/更新 ${changed} 个模板`)
  }
  if (store.skillUpdates.length) {
    const names = store.skillUpdates.map((u) => `${u.brand} ${u.from ?? '—'} → ${u.to}`).join('，')
    ElMessage.success(`厂商 skill 已升级：${names}`)
    store.skillUpdates = []
  }
}

onMounted(() => {
  void syncOnStart()
  void checkAppUpdate()
  timer = window.setInterval(() => void syncOnStart(), 30 * 60 * 1000)
})

onBeforeUnmount(() => {
  if (timer) window.clearInterval(timer)
})
</script>

<template>
  <div class="shell">
    <TitleBar />
    <div class="shell__body">
      <NavSidebar />
      <div class="shell__main">
        <TopBar />
        <main class="shell__content">
          <router-view v-slot="{ Component }">
            <transition name="page" mode="out-in">
              <component :is="Component" />
            </transition>
          </router-view>
        </main>
      </div>
    </div>
    <TaskDialog />
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  background: var(--np-bg);
}
.shell__body {
  flex: 1;
  display: flex;
  min-height: 0;
}
.shell__main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.shell__content {
  flex: 1;
  overflow-y: auto;
  padding: 18px 20px 32px;
}

.page-enter-active,
.page-leave-active {
  transition: opacity 0.15s ease, transform 0.15s ease;
}
.page-enter-from {
  opacity: 0;
  transform: translateY(4px);
}
.page-leave-to {
  opacity: 0;
}
</style>
