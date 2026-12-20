/**
 * 在架构中的位置：界面偏好状态（侧边栏折叠、主题）。
 *
 * 初学者先看这里：
 *   这类"跟业务无关、但用户希望保留"的界面状态放 store 最合适，
 *   因为刷新页面后还能从 localStorage 恢复，用户体验更连贯。
 *
 * 用到的 API / 关键概念：
 *   - 组合式 API 的 `ref` / `computed`；
 *   - localStorage 做简单的持久化。
 */
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

/** localStorage 中保存界面偏好的键 */
const APP_LAYOUT_KEY = 'mcode_management_layout'

interface AppLayoutState {
  sidebarCollapsed: boolean
  theme: 'light' | 'dark'
}

/** 从 localStorage 读出上次保存的界面偏好（读失败就用默认值） */
function loadLayoutState(): AppLayoutState {
  const fallback: AppLayoutState = { sidebarCollapsed: false, theme: 'light' }
  try {
    const raw = localStorage.getItem(APP_LAYOUT_KEY)
    if (!raw) return fallback
    const parsed = JSON.parse(raw) as Partial<AppLayoutState>
    return {
      sidebarCollapsed: Boolean(parsed.sidebarCollapsed),
      theme: parsed.theme === 'dark' ? 'dark' : 'light'
    }
  } catch {
    return fallback
  }
}

export const useAppStore = defineStore('app', () => {
  const initial = loadLayoutState()

  /** 侧边栏是否折叠 */
  const sidebarCollapsed = ref<boolean>(initial.sidebarCollapsed)

  /** 主题：light / dark */
  const theme = ref<'light' | 'dark'>(initial.theme)

  /** 侧边栏宽度（折叠时 64px，展开时 220px） */
  const sidebarWidth = computed(() => (sidebarCollapsed.value ? '64px' : '220px'))

  /** 把当前界面偏好写入 localStorage */
  function persist(): void {
    localStorage.setItem(
      APP_LAYOUT_KEY,
      JSON.stringify({ sidebarCollapsed: sidebarCollapsed.value, theme: theme.value })
    )
  }

  /** 切换侧边栏折叠状态 */
  function toggleSidebar(): void {
    sidebarCollapsed.value = !sidebarCollapsed.value
    persist()
  }

  /** 切换主题 */
  function toggleTheme(): void {
    theme.value = theme.value === 'light' ? 'dark' : 'light'
    persist()
  }

  return { sidebarCollapsed, theme, sidebarWidth, toggleSidebar, toggleTheme }
})
