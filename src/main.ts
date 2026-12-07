import { createApp, watch } from 'vue'
import { createPinia } from 'pinia'
import ElementPlus from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import * as ElementPlusIcons from '@element-plus/icons-vue'

import 'element-plus/dist/index.css'
import 'element-plus/theme-chalk/dark/css-vars.css'
import './styles/tokens.css'
import './styles/base.css'

import App from './App.vue'
import router from './router'
import { applyTheme, loadTheme } from './services/theme'
import { loadLocalSettings, saveLocalSettings } from './services/bridge'
import { markOnboarded } from './services/onboarding'
import { usePanelStore } from './stores/panel'

// 主题：默认深色控制台，可切浅色，选择记在本地
applyTheme(loadTheme())

const app = createApp(App)

for (const [name, comp] of Object.entries(ElementPlusIcons)) {
  app.component(name, comp as never)
}

async function bootstrap() {
  const pinia = createPinia()
  app.use(pinia)

  // 先读本机设置（NAS 连接、向导状态），再挂路由，避免升级后重新走向导
  const store = usePanelStore(pinia)
  try {
    const saved = await loadLocalSettings()
    if (saved) {
      const nas = saved.nas as Record<string, unknown> | undefined
      if (nas && nas.ip) {
        Object.assign(store.nas, nas)
        markOnboarded()
      }
      if (saved.brand) store.setBrand(saved.brand as never)
    }
  } catch {
    /* 读不到就按首次启动处理 */
  }

  // NAS 连接变化时落盘（用户配置目录，升级不丢）
  let saveTimer: ReturnType<typeof setTimeout> | undefined
  watch(
    () => store.nas,
    () => {
      clearTimeout(saveTimer)
      saveTimer = setTimeout(() => {
        void saveLocalSettings({ nas: { ...store.nas }, onboarded: true, brand: store.brand })
      }, 400)
    },
    { deep: true },
  )

  app.use(router)
  app.use(ElementPlus, { locale: zhCn })
  app.mount('#app')
}

void bootstrap()
