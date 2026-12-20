/**
 * 在架构中的位置：部门下拉选项的数据来源。
 *
 * ⚠️ 重要说明（初学者先看这里）：
 *   后端提供了 `GET /api/depts`（权限码复用 `system:user:list`），返回**扁平数组**。
 *   这里仍然保留「失败就降级为空列表」的兜底逻辑，原因有两个：
 *     1. 部门属于「锦上添花」的辅助信息，不该因为它缺失就让整个用户管理页报错；
 *     2. 兼容后端尚未部署 / 权限不足等情况，页面自动退化成"直接输入部门 ID"的数字输入框。
 *
 * 用到的 API / 关键概念：
 *   - 类型守卫（type guard）：用 `unknown` + `Array.isArray` 判断后端到底返回了
 *     数组还是 `{ list: [...] }` 分页对象，避免到处写 `any`。
 */
import { request } from './request'
import type { DeptOption } from '@/types/api'

/** 判断一个值是不是"扁平的部门数组"，并把字段名统一成 DeptOption */
function isDeptArray(value: unknown): value is Array<Record<string, unknown>> {
  return Array.isArray(value)
}

/**
 * 把后端返回的部门数据规范化成 DeptOption[]。
 * 做什么：兼容"裸数组"和"{ list: [...] }"两种形态，顺便兼容 camelCase / snake_case 字段名。
 * 为什么：接口细节还在演进，规范化放在一处可以随时调整，不影响业务页面。
 */
export function normalizeDeptList(raw: unknown): DeptOption[] {
  const source: unknown[] = isDeptArray(raw)
    ? raw
    : raw && typeof raw === 'object' && Array.isArray((raw as { list?: unknown }).list)
      ? ((raw as { list: unknown[] }).list as unknown[])
      : []

  const options: DeptOption[] = source.map((item, index) => {
    const record = (item && typeof item === 'object' ? item : {}) as Record<string, unknown>
    const id = Number(record.id ?? index + 1)
    const parentId = Number(record.parentId ?? record.parent_id ?? 0)
    const deptName = String(record.deptName ?? record.dept_name ?? record.name ?? `部门 ${id}`)
    return { id, parentId, deptName }
  })

  return options
}

/**
 * 拉取部门列表。
 * 做什么：请求后端拿部门数据，失败则返回空数组（不抛异常、不弹提示）。
 * 为什么：部门数据是"锦上添花"的辅助信息，不该因为它缺失就让整个页面报错。
 */
export async function getDeptOptions(): Promise<DeptOption[]> {
  try {
    const raw = await request.get<unknown>('/depts', {
      params: { page: 1, pageSize: 200 },
      silent: true
    })
    return normalizeDeptList(raw)
  } catch {
    return []
  }
}

/**
 * 把扁平的部门列表组装成树（el-tree-select 需要层级结构）。
 * 做什么：以 parentId 建立父子关系，parentId = 0 的当作根节点。
 * 为什么：后端若只提供扁平列表，前端也能正确渲染成树形选择器。
 */
export function buildDeptTree(options: DeptOption[]): DeptOption[] {
  const map = new Map<number, DeptOption & { children: DeptOption[] }>()
  options.forEach((option) => {
    map.set(option.id, { ...option, children: [] })
  })
  const roots: DeptOption[] = []
  map.forEach((node) => {
    const parent = node.parentId ? map.get(node.parentId) : undefined
    if (parent && parent !== node) {
      parent.children.push(node)
    } else {
      roots.push(node)
    }
  })
  return roots
}
