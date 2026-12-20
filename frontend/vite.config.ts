/**
 * 在架构中的位置：前端工程的「构建与开发服务器配置」文件。
 *   - Vite 读取本文件，决定：如何编译 .vue 单文件组件、如何解析 `@/` 别名、
 *     开发服务器监听哪个端口、`/api` 请求代理到哪里。
 *
 * 初学者先看这里：
 *   1. `plugins: [vue()]` —— 让 Vite 认识 `<script setup lang="ts">` 这种 Vue 单文件组件写法；
 *   2. `resolve.alias` —— 把 `@/` 映射到 `src/`，于是 `@/api/request` 等价于 `src/api/request`；
 *   3. `server.proxy` —— 开发时浏览器请求 `http://localhost:5173/api/users`，
 *      Vite 会把这个请求**原样转发**给后端 `http://127.0.0.1:3000/api/users`。
 *      这样前端代码里永远写相对路径 `/api/xxx`，不需要区分开发/生产环境，
 *      生产环境由 Nginx 做同样的反向代理。
 *
 * 用到的 API / 关键概念：
 *   - `defineConfig`：Vite 的配置工厂函数，返回一个配置对象；
 *   - `fileURLToPath` + `new URL('./src', import.meta.url)`：把相对路径转成绝对路径
 *     （Windows 上必须转，否则别名会变成反斜杠路径导致解析失败）。
 */
import { fileURLToPath, URL } from 'node:url'
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  plugins: [vue()],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url))
    }
  },
  server: {
    // 开发服务器端口，与 CONTRACT 第 2 节保持一致
    port: 5173,
    // 端口被占用时直接报错而不是自动跳到 5174，避免"代理指向了错误的后端"
    strictPort: true,
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:3000',
        changeOrigin: true
      }
    }
  },
  build: {
    outDir: 'dist',
    // Element Plus 是全量引入的，打包体积天然偏大，这里调高告警阈值避免干扰
    chunkSizeWarningLimit: 2048
  }
})
