/**
 * 在架构中的位置：路由表（静态部分）+ 路由守卫的安装入口。
 *
 * 初学者先看这里：
 *   本项目的路由分两部分：
 *     1. **静态路由**（本文件）：不依赖后端、任何时候都能访问的页面 ——
 *        登录页、404 页、个人中心。
 *     2. **动态路由**：由后端菜单表决定，在 `router/guard.ts` 里用 `router.addRoute()` 注册。
 *
 *   ⚠️ 一个容易踩的坑（务必理解）：
 *     "兜底路由"（`/:pathMatch(.*)*` → /404）**不能**在项目启动时就静态注册。
 *     因为动态路由此时还没注册，浏览器直接访问 /system/user 会被兜底路由抢先匹配，
 *     重定向到 /404，用户就永远进不去动态页面了。
 *     所以兜底路由放在 `router/guard.ts` 里，等动态路由注册完再挂上去。
 *
 * 用到的 API / 关键概念：
 *   - `createRouter` / `createWebHistory`：创建路由实例与 HTML5 历史模式；
 *   - 路由组件用`() => import(...)` 懒加载，首屏只加载需要的代码。
 */
import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router'
import Layout from '@/layout/index.vue'
import { setupRouterGuard } from './guard'

/**
 * 静态路由表。
 * 注意：这里**没有**兜底路由，原因见文件顶部注释。
 */
const staticRoutes: RouteRecordRaw[] = [
  {
    // 根路径重定向到首页（首页菜单由后端下发）
    path: '/',
    redirect: '/dashboard'
  },
  {
    path: '/login',
    name: 'Login',
    component: () => import('@/views/login/index.vue'),
    meta: { title: '登录', hidden: true }
  },
  {
    path: '/404',
    name: 'NotFound',
    component: () => import('@/views/error/404.vue'),
    meta: { title: '页面不存在', hidden: true }
  },
  {
    // 个人中心不在菜单里（菜单由后端下发），所以做成静态路由，用 Layout 包一层保持界面一致
    path: '/profile',
    name: 'Profile',
    component: Layout,
    meta: { title: '个人中心', icon: 'User' },
    children: [
      {
        path: '',
        name: 'ProfileIndex',
        component: () => import('@/views/profile/index.vue'),
        meta: { title: '个人中心', icon: 'User' }
      }
    ]
  }
]

const router = createRouter({
  history: createWebHistory(),
  routes: staticRoutes
})

/** 安装全局前置守卫（未登录拦截 + 动态路由加载） */
setupRouterGuard(router)

/**
 * 路由切换后把标题写到浏览器标签页。
 * 做什么：标题优先取路由 meta.title，取不到就用站点名。
 * 为什么：小细节，但能让多标签页场景好辨认。
 */
router.afterEach((to) => {
  const title = (to.meta?.title as string | undefined) ?? ''
  document.title = title ? `${title} - MCode 管理框架` : 'MCode 管理框架'
})

export default router
