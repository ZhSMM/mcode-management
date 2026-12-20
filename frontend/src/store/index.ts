/**
 * 在架构中的位置：Pinia（状态管理库）的入口 + 所有 store 的统一出口。
 *
 * 初学者先看这里：
 *   Pinia 相当于"全局共享的数据仓库"。组件里用 `useUserStore()` 就能拿到全局唯一的一份用户状态，
 *   任何地方改了，所有用到的地方都会跟着更新（响应式）。
 *   本文件只做两件事：
 *     1. 创建 pinia 实例（必须在挂载应用之前 `app.use(pinia)`）；
 *     2. 把三个 store 模块 re-export 出去，方便 `import { useUserStore } from '@/store'`。
 *
 * 用到的 API / 关键概念：
 *   - store 模块写法：`defineStore('user', () => { ... })` 里面直接写 state 和 action；
 *   - setup 写法的好处：可以用 ref/computed 组合出状态，类型推断更友好。
 */
import { createPinia } from 'pinia'

/** 全局唯一的 pinia 实例 */
export const pinia = createPinia()

export { useUserStore } from './modules/user'
export { usePermissionStore } from './modules/permission'
export { useAppStore } from './modules/app'

export default pinia
