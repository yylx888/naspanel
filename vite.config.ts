import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'

export default defineConfig({
  plugins: [vue()],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  server: {
    port: 5175,
    strictPort: true,
    watch: {
      // Windows + 杀软环境下原生 watcher 会漏事件（曾导致热更新停滞、页面跑旧模块），
      // 用轮询更稳，代价是轻微 CPU 开销
      usePolling: true,
      interval: 400,
      ignored: ['**/.*tmpdir/**', '**/.shots/**', '**/node_modules/**'],
    },
  },
  clearScreen: false,
})
