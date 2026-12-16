import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'

// 编译时刻（UTC ISO）注入前端，页脚显示 build 版本戳
const BUILD_ID = new Date().toISOString()

export default defineConfig({
  plugins: [vue()],
  define: {
    __BUILD_ID__: JSON.stringify(BUILD_ID),
  },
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