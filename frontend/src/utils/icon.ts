/**
 * 在架构中的位置：通用图标工具（校验后端下发的图标名是否真实存在）。
 *
 * 初学者先看这里：
 *   后端 sys_menu.icon 只是一个字符串（例如 "User"），
 *   前端把它交给 <component :is="..." /> 渲染。
 *   如果字符串写错了，Vue 会在控制台报 "Failed to resolve component"，
 *   页面上则显示成空白。用 hasIcon() 先判断一下就能避免这种噪音。
 *
 * 用到的 API / 关键概念：
 *   - `import * as X`：导入一个模块的所有导出，这里拿到全部图标组件。
 */
import * as ElementPlusIconsVue from '@element-plus/icons-vue'

const registry = ElementPlusIconsVue as unknown as Record<string, unknown>

/**
 * 判断某个图标名是否存在。
 * 做什么：在 Element Plus 图标表里查这个名字。
 * 为什么用 hasOwnProperty：避免命中 Object.prototype 上的 toString / constructor 之类。
 */
export function hasIcon(name: string | null | undefined): boolean {
  if (!name) return false
  return Object.prototype.hasOwnProperty.call(registry, name)
}
