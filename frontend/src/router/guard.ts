/**
 * 在架构中的位置：全局前置路由守卫 —— 本前端"权限 + 动态路由"的调度中心。
 *
 * 初学者先看这里（守卫的完整流程）：
 *
 *   每次路由跳转都会依次经过下面几步：
 *
 *   ① 没 token？
 *        → 是：白名单（/login、/404）放行；否则跳 `/login?redirect=<原路径>`
 *                （登录成功后就能原路返回）
 *        → 否：继续
 *
 *   ② 已登录还想访问 /login？
 *        → 是：直接回首页（避免已登录用户在地址栏敲 /login）
 *
 *   ③ 用户资料还没加载（刷新页面后 store 是空的）？
 *        → 是：调 GET /api/auth/profile 拿到 用户 / 角色 / 权限码
 *
 *   ④ 动态路由还没注册？
 *        → 是：调 GET /api/menus/routes，把后端路由树转成 Vue Router 路由并 addRoute 注册，
 *              同时挂上兜底路由；然后 `next({...})` **重新发起一次跳转**，
 *              因为刚才那次跳转是在"路由还不存在"的状态下解析的。
 *
 *   ⑤ 都准备好了 → next()，放行。
 *
 * 用到的 API / 关键概念：
 *   - `router.beforeEach`：全局前置守卫，`next()` 决定放行/重定向/中止；
 *   - `router.addRoute`：运行时动态注册路由；
 *   - `next({ ...to, replace: true })`：用新的地址重新导航一次（替换当前历史记录）。
 */
import type { RouteLocationNormalized, Router } from 'vue-router'
import { usePermissionStore, useUserStore } from '@/store'

/** 无需登录即可访问的路径白名单 */
const WHITE_LIST = ['/login', '/404']

/**
 * 兜底路由：所有没有匹配到的地址都跳到 /404。
 * 做什么：定义一个通配路径路由。
 * 为什么不在静态路由里直接放它？
 *   因为动态路由要等守卫里异步加载完才注册；
 *   如果兜底路由先注册，用户直接访问 /system/user 会被它抢先匹配 → 变成 /404，进不去动态页面。
 */
const catchAllRoute = {
  path: '/:pathMatch(.*)*',
  name: 'CatchAll',
  redirect: '/404'
}

/**
 * 安装全局前置守卫。
 * 做什么：把上面那套流程写成一个 beforeEach 回调，交给 router 执行。
 * 为什么用参数传入 router 而不是 import：避免 router/index.ts ↔ guard.ts 循环依赖。
 */
export function setupRouterGuard(router: Router): void {
  router.beforeEach(async (to: RouteLocationNormalized, _from, next) => {
    const userStore = useUserStore()
    const permissionStore = usePermissionStore()

    /* ---------- ① 未登录 ---------- */
    if (!userStore.token) {
      if (WHITE_LIST.includes(to.path)) {
        next()
        return
      }
      next({ path: '/login', query: { redirect: to.fullPath } })
      return
    }

    /* ---------- ② 已登录还去登录页 ---------- */
    if (to.path === '/login') {
      next({ path: '/' })
      return
    }

    /* ---------- ③ 加载用户资料（角色 / 权限码） ---------- */
    if (!userStore.profileLoaded) {
      try {
        await userStore.fetchProfile()
      } catch {
        // 资料都拿不到，说明 token 失效了，清干净重新登录
        userStore.clearSession()
        next({ path: '/login', query: { redirect: to.fullPath } })
        return
      }
    }

    /* ---------- ④ 加载并注册动态路由 ---------- */
    if (!permissionStore.isLoaded) {
      try {
        await permissionStore.fetchRoutes()
        // 把后端菜单生成的路由逐条注册到 Vue Router
        permissionStore.generatedRoutes.forEach((route) => {
          router.addRoute(route)
        })
        // 动态路由注册完毕后再挂兜底路由，此时未授权的地址才会正确地跳到 /404
        router.addRoute(catchAllRoute)
      } catch (error) {
        console.error('[router/guard] 加载动态路由失败：', error)
        next('/404')
        return
      }

      // 关键一步：刚才的跳转是在"动态路由还不存在"时解析的（可能匹配到了空），
      // 这里用同一个目标地址重新导航一次，这次就能正确匹配到新注册的路由。
      next({
        path: to.path,
        query: to.query,
        hash: to.hash,
        replace: true
      })
      return
    }

    /* ---------- ⑤ 放行 ---------- */
    next()
  })
}
