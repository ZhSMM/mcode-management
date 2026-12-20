/**
 * 在架构中的位置：全局 TypeScript 类型声明（`.d.ts` 文件不产生运行时代码）。
 *
 * 初学者先看这里：
 *   1. `/// <reference types="vite/client" />` 让编辑器认识 `import.meta.env`、
 *      `*.css` 这类由 Vite 处理的资源；
 *   2. 下面重新声明 `ImportMetaEnv`，把 `VITE_API_BASE_URL` 的类型从 `any` 收窄成 `string`，
 *      写错变量名会直接编译报错。
 *
 * 用到的 API / 关键概念：
 *   - 环境变量：只有 `VITE_` 前缀的变量才会被注入到前端代码里（防止密钥泄露到浏览器）。
 */

/* eslint-disable no-var */
declare var __APP_TITLE__: string

interface ImportMetaEnv {
  /** 后端 API 前缀，开发走 Vite 代理，生产由 Nginx 反代 */
  readonly VITE_API_BASE_URL: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}
