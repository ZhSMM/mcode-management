/**
 * 在架构中的位置：应用入口文件（main.ts）。
 *
 * 初学者先看这里：
 *   这个文件负责"把所有零件装起来"，顺序很重要：
 *     1. 创建 Vue 应用；
 *     2. 安装 pinia（状态管理）→ 必须在使用 store 的组件挂载之前；
 *     3. 安装 router（路由）→ 这一步会触发**第一次路由跳转**，也就是触发路由守卫；
 *     4. 安装 Element Plus（组件库）+ 中文语言包；
 *     5. 全量注册 Element Plus 图标（后端下发的 meta.icon 就是图标组件名）；
 *     6. 注册自定义指令 v-permission / v-role；
 *     7. 注册 401 统一处理函数；
 *     8. 挂载到 index.html 里的 <div id="app">。
 *
 * 用到的 API / 关键概念：
 *   - `app.use(plugin)`：安装一个插件（pinia / router / element-plus 都算插件）；
 *   - `app.component(name, comp)`：注册全局组件，这里用来注册图标；
 *   - `app.directive(name, dir)`：注册全局指令。
 */
import { createApp } from 'vue'
import ElementPlus from 'element-plus'
import 'element-plus/dist/index.css'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import * as ElementPlusIconsVue from '@element-plus/icons-vue'
import type { Component } from 'vue'

import App from './App.vue'
import router from './router'
import { pinia, usePermissionStore, useUserStore } from './store'
import { permissionDirective, roleDirective } from './directives/permission'
import { setUnauthorizedHandler } from './api/request'
import './styles/index.css'

const app = createApp(App)

/* 1. 状态管理（必须最先安装，路由守卫里要用 store） */
app.use(pinia)

/* 2. 路由（安装时会触发首次导航 → 路由守卫开始工作） */
app.use(router)

/* 3. UI 组件库（全量引入，简化配置；语言包切成中文） */
app.use(ElementPlus, { locale: zhCn })

/* 4. 全量注册 Element Plus 图标。
      后端 sys_menu.icon 存的就是图标组件名（如 "User"、"Setting"），
      注册之后模板里可以直接 <component :is="meta.icon" /> 渲染。 */
const icons = ElementPlusIconsVue as unknown as Record<string, Component>
Object.keys(icons).forEach((name) => {
  app.component(name, icons[name])
})

/* 5. 自定义权限指令 */
app.directive('permission', permissionDirective)
app.directive('role', roleDirective)

/* 6. 401 统一处理：
      axios 拦截器收到 401 时只负责清 token，具体"跳登录页"由这里决定，
      这样 request.ts 就不需要 import router，避免循环依赖。 */
setUnauthorizedHandler(() => {
  const userStore = useUserStore()
  const permissionStore = usePermissionStore()

  userStore.clearSession()
  // 动态路由也要清掉，否则下一个登录的用户会看到上一个人的菜单
  permissionStore.reset()

  const current = router.currentRoute.value
  // 已经在登录页（比如登录本身失败返回 401）就别跳了，否则会把 redirect 参数冲掉
  if (current.path === '/login') return

  router.replace({
    path: '/login',
    query: current.fullPath && current.fullPath !== '/' ? { redirect: current.fullPath } : {}
  })
})

/* 7. 挂载 */
app.mount('#app')
