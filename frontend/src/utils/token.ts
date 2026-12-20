/**
 * 在架构中的位置：token 的读写封装（全局状态的一部分）。
 *
 * 初学者先看这里：
 *   token 存在浏览器 `localStorage` 里，刷新页面不会丢；
 *   这里刻意做成一个独立的、无任何依赖的小文件，
 *   是为了避免 `api/request.ts` ↔ `store/user.ts` ↔ `router` 三者互相 import 形成**循环依赖**。
 *
 * 用到的 API / 关键概念：
 *   - localStorage：键值对形式的浏览器本地存储，只能存字符串。
 */

/** localStorage 中保存 token 的键名 */
export const TOKEN_KEY = 'mcode_management_token'

/** 读取 token，没登录时返回空字符串 */
export function getToken(): string {
  return localStorage.getItem(TOKEN_KEY) ?? ''
}

/** 保存 token（登录成功后调用） */
export function setToken(token: string): void {
  localStorage.setItem(TOKEN_KEY, token)
}

/** 清除 token（退出登录或收到 401 时调用） */
export function clearToken(): void {
  localStorage.removeItem(TOKEN_KEY)
}
