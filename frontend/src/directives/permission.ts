/**
 * 在架构中的位置：自定义权限指令 `v-permission` 与 `v-role`（CONTRACT 第 11 节）。
 *
 * 初学者先看这里：
 *   自定义指令 = "写给 DOM 元素看的一套规则"。用起来像这样：
 *
 *     <el-button v-permission="'system:user:create'">新增</el-button>
 *     <el-button v-role="'admin'">只有超管能看到</el-button>
 *
 *   执行逻辑：
 *     1. 元素挂载时（mounted）读取指令参数 value；
 *     2. 从 user store 取出权限码集合 / 角色码集合；
 *     3. 集合里含 '*' → 一律放行；否则精确匹配；
 *     4. 没权限就把元素从 DOM 里删掉（不是简单隐藏，避免用户用 Tab 键聚焦到它）。
 *
 *   ⚠️ 安全提醒：前端隐藏按钮只是"体验优化"，后端**必须**自己做权限校验，
 *      否则用户绕过界面直接调接口就���能越权（CONTRACT 第 7 节开头有强调）。
 *
 * 用到的 API / 关键概念：
 *   - Vue 指令钩子：beforeMount（插入 DOM 前）、mounted（插入后）、updated（更新后）；
 *   - `el.parentNode?.removeChild(el)`：安全地移除元素（父节点可能已经不在了）。
 */
import type { Directive, DirectiveBinding } from 'vue'
import { useUserStore } from '@/store/modules/user'

/** 指令参数可以是单个权限码/角色码，也可以是数组（满足其一即可） */
export type PermissionValue = string | string[]

/**
 * 判断当前用户是否满足指令要求。
 * 做什么：从 user store 读权限码（或角色码）集合，做 '*' 通配 + 精确匹配。
 * 为什么：'*' 是后端给超级管理员的万能权限（CONTRACT 第 8 节）。
 */
function isAllowed(value: PermissionValue, type: 'permission' | 'role'): boolean {
  const codes = Array.isArray(value) ? value : [value]
  const required = codes.filter((code) => typeof code === 'string' && code.trim() !== '')
  // 没写参数 = 不做限制
  if (required.length === 0) return true

  const userStore = useUserStore()
  const owned = type === 'permission' ? userStore.permissions : userStore.roles

  // '*' 表示全部通过
  if (owned.includes('*')) return true

  // 数组形式：满足其中任意一个即可
  return required.some((code) => owned.includes(code))
}

/**
 * 无权限时的统一处理：先隐藏（beforeMount 阶段元素还没进 DOM），
 * mounted 之后再真正从 DOM 里移除。
 */
function applyPermission(el: HTMLElement, binding: DirectiveBinding<PermissionValue>, type: 'permission' | 'role'): void {
  const allowed = isAllowed(binding.value, type)

  if (allowed) {
    el.removeAttribute('data-permission-hidden')
    el.style.display = ''
    return
  }

  el.setAttribute('data-permission-hidden', 'true')
  el.style.display = 'none'

  // 元素已插入 DOM 时才移除；未插入（beforeMount）时 parentNode 为 null，这里直接跳过
  if (el.parentNode) {
    el.parentNode.removeChild(el)
  }
}

/**
 * `v-permission` 指令：按权限码控制元素显示。
 * 用法：v-permission="'system:user:create'" 或 v-permission="['a','b']"（满足其一即可）
 */
export const permissionDirective: Directive<HTMLElement, PermissionValue> = {
  // 元素即将插入 DOM：先隐藏，避免出现"闪一下再消失"的观感
  beforeMount(el, binding) {
    applyPermission(el, binding, 'permission')
  },
  // 元素已插入 DOM：确认无权限后彻底移除
  mounted(el, binding) {
    applyPermission(el, binding, 'permission')
  },
  // 数据更新后重新判定（例如权限在运行期发生了变化）
  updated(el, binding) {
    applyPermission(el, binding, 'permission')
  }
}

/**
 * `v-role` 指令：按角色码控制元素显示。
 * 用法：v-role="'admin'"
 */
export const roleDirective: Directive<HTMLElement, PermissionValue> = {
  beforeMount(el, binding) {
    applyPermission(el, binding, 'role')
  },
  mounted(el, binding) {
    applyPermission(el, binding, 'role')
  },
  updated(el, binding) {
    applyPermission(el, binding, 'role')
  }
}

/**
 * 类型增强：告诉 vue-tsc "模板里可以用 v-permission / v-role"。
 * 这样在写错指令名或参数类型时，编辑器会直接标红提示。
 */
declare module 'vue' {
  interface GlobalDirectives {
    vPermission: typeof permissionDirective
    vRole: typeof roleDirective
  }
}
