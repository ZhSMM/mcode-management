/**
 * 在架构中的位置：用户状态仓库（token / 当前用户 / 角色 / 权限码）。
 *
 * 初学者先看这里：
 *   这是全应用最"敏感"的一个 store，它保存了：
 *     - token：身份凭证，存在 localStorage 里（见 utils/token.ts）；
 *     - user：当前登录人的资料；
 *     - roles：角色码数组，如 ['admin']；
 *     - permissions：权限码数组，如 ['system:user:create']，其中 '*' 代表全部权限。
 *   `v-permission` / `v-role` 两个自定义指令就是从这里取权限做判定的。
 *
 * 用到的 API / 关键概念：
 *   - Pinia setup 写法：ref 存状态，function 是 action（可以 async）；
 *   - 本文件**不直接** import router，避免 router ↔ store 循环依赖；
 *     "退出登录后跳登录页"由调用方（Navbar / guard）决定跳哪里。
 */
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { getProfile, login as loginApi, logout as logoutApi } from '@/api/auth'
import type { CurrentUser, LoginRequest } from '@/types/api'
import { clearToken, getToken, setToken } from '@/utils/token'

export const useUserStore = defineStore('user', () => {
  /** token（初始化时从 localStorage 恢复，这样刷新页面不会掉登录） */
  const token = ref<string>(getToken())

  /** 当前登录用户资料 */
  const user = ref<CurrentUser | null>(null)

  /** 角色码数组，例如 ['admin'] */
  const roles = ref<string[]>([])

  /** 权限码数组，例如 ['*'] 或 ['system:user:list'] */
  const permissions = ref<string[]>([])

  /** 资料是否已从后端加载过（路由守卫靠它决定要不要再调 /auth/profile） */
  const profileLoaded = ref(false)

  /** 是否已登录 */
  const isLoggedIn = computed(() => Boolean(token.value))

  /** 是否拥有全部权限（permissions 里有 '*'） */
  const isSuperAdmin = computed(() => permissions.value.includes('*'))

  /** 当前用户昵称（没有昵称就退回账号） */
  const displayName = computed(() => user.value?.nickname || user.value?.username || '未登录')

  /**
   * 登录。
   * 做什么：调后端登录接口，拿到 token 就存起来。
   * 为什么只存 token 不存权限：权限统一由路由守卫再调一次 /auth/profile 获取，
   *       这样"角色被改动后重新登录即可生效"的语义最清晰（CONTRACT 第 11 节路由守卫流程）。
   */
  async function login(form: LoginRequest): Promise<void> {
    const result = await loginApi(form)
    token.value = result.token
    setToken(result.token)
    // 登录接口也会返回用户信息，先塞进去让导航栏立刻能显示昵称，
    // profileLoaded 仍保持 false，交给路由守卫统一刷新。
    user.value = result.user
    roles.value = result.roles ?? []
    permissions.value = result.permissions ?? []
    profileLoaded.value = false
  }

  /**
   * 拉取当前用户资料（含角色与权限码）。
   * 做什么：GET /auth/profile，把 user / roles / permissions 存进 store。
   * 为什么：刷新页面后 store 是空的，必须重新拉一次才知道用户是谁、能看什么。
   */
  async function fetchProfile(): Promise<void> {
    const profile = await getProfile()
    user.value = profile.user
    roles.value = profile.roles ?? []
    permissions.value = profile.permissions ?? []
    profileLoaded.value = true
  }

  /**
   * 退出登录。
   * 做什么：通知后端 + 清空本地所有登录状态。
   * 为什么：清 localStorage 是必须的，否则刷新页面又"自动登录"了。
   */
  async function logout(): Promise<void> {
    try {
      await logoutApi()
    } catch {
      // 后端通知失败也要继续清本地状态，用户一定要能退出登录
    }
    clearSession()
  }

  /** 只清本地状态（收到 401 时也会调用） */
  function clearSession(): void {
    token.value = ''
    user.value = null
    roles.value = []
    permissions.value = []
    profileLoaded.value = false
    clearToken()
  }

  /**
   * 是否拥有某个权限码。
   * 做什么：permissions 里含 '*' 一律为 true；否则精确匹配权限码。
   * 为什么：'*' 是后端给超级管理员的"万能通行证"（CONTRACT 第 8 节）。
   */
  function hasPermission(code: string): boolean {
    if (!code) return true
    if (permissions.value.includes('*')) return true
    return permissions.value.includes(code)
  }

  /** 是否拥有某个角色码 */
  function hasRole(code: string): boolean {
    if (!code) return true
    if (roles.value.includes('*')) return true
    return roles.value.includes(code)
  }

  return {
    token,
    user,
    roles,
    permissions,
    profileLoaded,
    isLoggedIn,
    isSuperAdmin,
    displayName,
    login,
    fetchProfile,
    logout,
    clearSession,
    hasPermission,
    hasRole
  }
})
