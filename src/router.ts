import { createRouter, createWebHashHistory } from 'vue-router'
import { isOnboarded } from '@/services/onboarding'

const router = createRouter({
  // Tauri 打包后是 file:// 协议，必须用 hash 模式
  history: createWebHashHistory(),
  routes: [
    {
      path: '/setup',
      name: 'setup',
      component: () => import('@/views/WizardView.vue'),
      meta: { blank: true },
    },
    {
      path: '/',
      component: () => import('@/layouts/ShellLayout.vue'),
      children: [
        { path: '', redirect: '/store' },
        {
          path: 'store',
          name: 'store',
          component: () => import('@/views/StoreView.vue'),
          meta: { title: '应用商店', icon: 'Grid' },
        },
        {
          path: 'apps',
          name: 'apps',
          component: () => import('@/views/MyAppsView.vue'),
          meta: { title: '我的应用', icon: 'Box' },
        },
        {
          path: 'bundles',
          name: 'bundles',
          component: () => import('@/views/BundlesView.vue'),
          meta: { title: '套件', icon: 'Files' },
        },
        {
          path: 'tunnel',
          name: 'tunnel',
          component: () => import('@/views/TunnelView.vue'),
          meta: { title: '内网穿透', icon: 'Connection' },
        },
        {
          path: 'backup',
          name: 'backup',
          component: () => import('@/views/BackupView.vue'),
          meta: { title: '备份与迁移', icon: 'FolderOpened' },
        },
        {
          path: 'settings',
          name: 'settings',
          component: () => import('@/views/SettingsView.vue'),
          meta: { title: '设置', icon: 'Setting' },
        },
        {
          path: 'about',
          name: 'about',
          component: () => import('@/views/AboutView.vue'),
          meta: { title: '关于与更新', icon: 'InfoFilled' },
        },
        {
          path: 'subscription',
          name: 'subscription',
          component: () => import('@/views/SubscriptionView.vue'),
          meta: { title: '管理订阅' },
        },
      ],
    },
    { path: '/:pathMatch(.*)*', redirect: '/store' },
  ],
})

// 首次启动（还没走完初始化向导）一律先进向导，不要直接甩到商店页
router.beforeEach((to) => {
  if (!isOnboarded() && to.path !== '/setup') {
    return { path: '/setup' }
  }
  return true
})

export default router
