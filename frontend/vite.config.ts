import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'

export default defineConfig({
  plugins: [vue()],
  resolve: {
    alias: {
      // 👇 使用标准的 ESM 语法解析路径
      '@': fileURLToPath(new URL('./src', import.meta.url))
    }
  },
  server: {
    // 向局域网开放（http://<宿主机IP>:5173）
    host: '0.0.0.0',
    port: 5173,
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:1103',
        changeOrigin: true
      }
    }
  },
  preview: {
    host: '0.0.0.0',
    port: 4173
  }
})