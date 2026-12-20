/**
 * 在架构中的位置：路由 `meta` 的类型增强声明。
 *
 * 初学者先看这里：
 *   Vue Router 允许我们往 `route.meta` 上挂任意字段（标题、图标、权限码……），
 *   但默认它只知道 `meta` 是 `Record<string, unknown>`，写 `route.meta.title` 会有类型报错。
 *   这里用「模块增强」的方式告诉 TypeScript：meta 里有哪些自定义字段、分别是什么类型。
 *
 * 用到的 API / 关键概念：
 *   - `declare module 'vue-router'`：对第三方库已有的类型做"加字段"，不覆盖原定义；
 *   - 字段全部设为可选（`?`），因为不是每条路由都会填 meta。
 */

import 'vue-router'

declare module 'vue-router' {
  interface RouteMeta {
    /** 页面标题（面包屑 / 侧边栏 / 浏览器标题） */
    title?: string
    /** Element Plus 图标组件名 */
    icon?: string
    /** 访问所需权限码 */
    permission?: string
    /** 侧边栏是否隐藏 */
    hidden?: boolean
    /** 是否 keep-alive 缓存 */
    keepAlive?: boolean
    /** 是否总是显示父级菜单 */
    alwaysShow?: boolean
    /** 同级排序号 */
    order?: number
  }
}

export {}
