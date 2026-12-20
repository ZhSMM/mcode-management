/**
 * 在架构中的位置：**动态路由**的核心（CONTRACT 第 11 节）。
 *
 * 初学者先看这里（这是整个前端最需要理解的一段）：
 *   普通后台管理系统把路由写死在代码里；本项目改成"运行时根据后端数据生成"。
 *   流程是这样的：
 *
 *     后端 sys_menu 表
 *          │  GET /api/menus/routes（后端只返回当前用户有权限的菜单）
 *          ▼
 *     backendRoutes（本 store 保存的原始路由树）
 *          │  toRouteRecord()：把后端 JSON 转成 Vue Router 的 RouteRecordRaw
 *          │  resolveComponent()：把 component 字符串映射成真正的 Vue 组件
 *          ▼
 *     generatedRoutes
 *          │  router.addRoute()（在 router/guard.ts 里调用）
 *          ▼
 *     浏览器地址栏真正能访问的路由
 *
 *   组件映射靠 Vite 的 `import.meta.glob`：
 *     用它对 src/views 下所有 .vue 文件做一次 glob 匹配，
 *     会在**编译期**生成一个「文件路径 → 加载函数」的表。Vite 靠这个实现"路由懒加载"（按需下载代码）。
 *     后端给的 component 字段 `views/system/user/index` 对应表里的键 `views/system/user/index.vue`。
 *
 * 用到的 API / 关键概念：
 *   - `import.meta.glob`：Vite 独有的编译期宏，路径必须是字面量，不能用变量拼接；
 *   - `RouteRecordRaw`：Vue Router 的路由配置对象；
 *   - `router.addRoute`：运行时动态注册路由（静态路由表做不到）。
 */
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import type { Component } from 'vue'
import type { RouteMeta, RouteRecordRaw } from 'vue-router'
import { getRoutes } from '@/api/menu'
import type { BackendRoute } from '@/types/api'

/** 组件加载函数：Vue Router 支持这种"返回 Promise 的函数"作为 component，实现懒加载 */
type ComponentLoader = () => Promise<Component>

/**
 * 组件映射表（编译期生成）。
 *
 * ⚠️ 注意相对路径：
 *   本文件位于 `src/store/modules/`，所以要用 `../../` 才能回到 `src/` 目录。
 *   （契约里写的 `../views` 是以 `src/store/` 为基准的简写，这里按实际位置写 `../../`。）
 *
 * glob 生成的键形如 '../../views/system/user/index.vue'，
 * 值是一个"加载该组件的函数"，Vue Router 用它实现路由懒加载。
 */
const viewModules = import.meta.glob<Component>('../../views/**/*.vue')

/** 布局组件映射表：目录节点（component = "Layout"）用它 */
const layoutModules = import.meta.glob<Component>('../../layout/index.vue')

/** 布局组件在映射表中的键 */
const LAYOUT_KEY = '../../layout/index.vue'

/**
 * 规范化后的组件映射表：键是 'views/system/user/index.vue' 这种写法，
 * 正好对应后端 sys_menu.component 字段（只是多一个 .vue 后缀）。
 * 做什么：把 glob 的相对路径键去掉 '../' 前缀，统一成"以 views/ 开头"的绝对写法。
 * 为什么：这样查表时不依赖 glob 写在哪一层目录，前后端字段能一一对应。
 */
const viewComponents = new Map<string, ComponentLoader>()
Object.entries(viewModules).forEach(([key, loader]) => {
  viewComponents.set(key.replace(/^(\.\.\/)+/, ''), loader as ComponentLoader)
})

/**
 * 找到布局组件的加载函数。
 * 做什么：在 glob 映射表里查 Layout 对应的键。
 * 为什么：目录型菜单（component = "Layout"）必须渲染布局组件，否则没有侧边栏。
 */
function resolveLayout(): ComponentLoader | null {
  return (layoutModules[LAYOUT_KEY] as ComponentLoader | undefined) ?? null
}

/**
 * 把后端返回的 component 字符串映射成组件加载函数。
 * 做什么：拼出组件路径（如 'views/system/user/index.vue'）然后查表。
 * 为什么：后端只存字符串（存数据库更方便），前端在运行时把它变回真正的组件。
 */
function resolveComponent(component: string | null | undefined): ComponentLoader | null {
  if (!component) return null
  const raw = component.trim()
  if (raw === 'Layout') return resolveLayout()

  // 统一去掉前缀 "./"、"/" 以及结尾的 ".vue"，兼容后端可能出现的不同写法
  let path = raw.replace(/^\.?\//, '')
  if (path.endsWith('.vue')) path = path.slice(0, -4)

  return viewComponents.get(`${path}.vue`) ?? null
}

/**
 * 把后端 meta 转成前端路由 meta。
 * 做什么：补齐缺省值（标题、图标、权限码、排序号等）。
 * 为什么：后端可能没返回某些字段，前端必须有默认值兜底，否则页面上会出现空白标题。
 */
function buildMeta(node: BackendRoute): RouteMeta {
  const meta = node.meta ?? {}
  return {
    title: meta.title || node.name,
    icon: meta.icon || '',
    permission: meta.permission || '',
    hidden: Boolean(meta.hidden),
    keepAlive: Boolean(meta.keepAlive),
    alwaysShow: Boolean(meta.alwaysShow),
    order: Number(meta.order ?? 0)
  }
}

/**
 * 把子路由的相对路径拼成完整路径。
 * 做什么：parentPath = '/system'、childPath = 'user' → '/system/user'。
 * 为什么：后端约定"目录用 / 开头，子菜单用相对路径"，拼接后才能生成可跳转的 URL。
 */
function resolveChildPath(parentPath: string, childPath: string): string {
  if (!childPath) return parentPath
  if (childPath.startsWith('/')) return childPath
  return `${parentPath.replace(/\/$/, '')}/${childPath}`
}

/**
 * 把一个后端路由节点转换成 Vue Router 的路由对象。
 *
 * 做什么：1) 找到组件；2) 递归处理子节点；3) 组装 meta。
 * 为什么顶层非 Layout 的节点要"套一层 Layout"：
 *   后端把「首页」配成了菜单型（component = views/dashboard/index）而不是目录型，
 *   如果直接注册，用户访问首页时就没有侧边栏和顶部导航栏了。
 *   所以这里给它外面包一层 Layout，URL 仍然是 /dashboard，不影响用户体验。
 */
function toRouteRecord(node: BackendRoute, isTopLevel: boolean): RouteRecordRaw | null {
  const loader = resolveComponent(node.component)
  if (!loader) {
    console.warn(
      `[permission] 组件不存在：${node.component}（路由名 ${node.name}），该菜单已跳过。` +
        '请检查后端 sys_menu.component 字段是否与 src/views 下的文件路径一致。'
    )
    return null
  }

  const meta = buildMeta(node)

  const children = (node.children ?? [])
    .map((child) => toRouteRecord(child, false))
    .filter((item): item is RouteRecordRaw => item !== null)

  const layout = resolveLayout()

  // 顶层且不是目录（例如首页）：外面套一层 Layout，保证页面框架完整
  if (isTopLevel && node.component !== 'Layout' && layout) {
    return {
      path: node.path,
      name: node.name,
      component: layout,
      meta,
      children: [
        {
          path: '',
          name: `${node.name}View`,
          component: loader,
          meta
        }
      ]
    }
  }

  // 有子菜单（目录型）：可以带 redirect
  // 注意：Vue Router 的类型里"叶子路由"不允许同时出现 component 和 redirect，
  //      而目录型路由（带 children）是可以的，所以这里分两种情况返回。
  if (children.length > 0) {
    return {
      path: node.path,
      name: node.name,
      component: loader,
      meta,
      children,
      // 后端没给重定向地址时，默认指向第一个子菜单，避免点击目录后看到空白页
      redirect: node.redirect ?? resolveChildPath(node.path, children[0].path)
    }
  }

  // 叶子菜单（菜单型 / 按钮不会出现在路由树里）
  return {
    path: node.path,
    name: node.name,
    component: loader,
    meta
  }
}

/**
 * 排序辅助：同级菜单按 meta.order 升序（后端一般已排好，这里兜底）。
 */
function sortByOrder(routes: BackendRoute[]): BackendRoute[] {
  return [...routes]
    .sort((a, b) => (a.meta?.order ?? 0) - (b.meta?.order ?? 0))
    .map((route) => ({ ...route, children: sortByOrder(route.children ?? []) }))
}

export const usePermissionStore = defineStore('permission', () => {
  /** 后端返回的原始路由树（侧边栏菜单也用它来渲染） */
  const backendRoutes = ref<BackendRoute[]>([])

  /** 转换后的 Vue Router 路由对象（待 addRoute 注册） */
  const generatedRoutes = ref<RouteRecordRaw[]>([])

  /** 是否已经加载过一次（路由守卫靠它避免重复请求） */
  const isLoaded = ref(false)

  /** 侧边栏用的菜单树（与路由树同源） */
  const menuTree = computed<BackendRoute[]>(() => backendRoutes.value)

  /**
   * 拉取并生成动态路由。
   * 做什么：1) 调后端拿路由树；2) 排序；3) 转成 Vue Router 路由对象。
   * 为什么：真正的 `router.addRoute` 放在 guard.ts 里做，
   *       因为只有路由模块自己才能安全地调用 addRoute（避免循环依赖）。
   */
  async function fetchRoutes(): Promise<void> {
    const routes = await getRoutes()
    const sorted = sortByOrder(routes ?? [])
    backendRoutes.value = sorted
    generatedRoutes.value = sorted
      .map((node) => toRouteRecord(node, true))
      .filter((item): item is RouteRecordRaw => item !== null)
    isLoaded.value = true
  }

  /** 清空（退出登录时调用，否则下一个登录用户会看到上一个人的菜单） */
  function reset(): void {
    backendRoutes.value = []
    generatedRoutes.value = []
    isLoaded.value = false
  }

  return { backendRoutes, generatedRoutes, isLoaded, menuTree, fetchRoutes, reset }
})
