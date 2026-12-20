/**
 * 在架构中的位置：菜单/路由相关接口（CONTRACT 7.2）。
 *
 * 初学者先看这里：
 *   - `getRoutes()` 是整个前端**动态路由**的源头：后端根据当前用户的角色，
 *     只返回他有权限访问的 M/C 类型菜单，前端据此生成侧边栏和路由表；
 *   - 按钮（F）不会出现在路由树里，但它们的权限码会出现在用户的 `permissions` 数组中，
 *     由 `v-permission` 指令用来控制按钮显示。
 *
 * 用到的 API / 关键概念：
 *   - F（按钮）没有 path / component，字段值为 null。
 */
import { request } from './request'
import type {
  BackendRoute,
  MenuListQuery,
  MenuSaveRequest,
  MenuTreeNode,
  PageResult,
  SysMenu
} from '@/types/api'

/** GET /menus/routes —— 当前用户可访问的路由树（动态路由数据源） */
export function getRoutes(): Promise<BackendRoute[]> {
  return request.get<BackendRoute[]>('/menus/routes')
}

/** GET /menus —— 菜单扁平列表（菜单管理页表格用） */
export function getMenus(params?: MenuListQuery): Promise<PageResult<SysMenu>> {
  return request.get<PageResult<SysMenu>>('/menus', { params })
}

/** GET /menus/tree —— 菜单树（角色分配权限时勾选用） */
export function getMenuTree(): Promise<MenuTreeNode[]> {
  return request.get<MenuTreeNode[]>('/menus/tree')
}

/** POST /menus —— 新增菜单 */
export function createMenu(data: MenuSaveRequest): Promise<unknown> {
  return request.post<unknown>('/menus', data)
}

/** PUT /menus/{id} —— 修改菜单 */
export function updateMenu(id: number, data: MenuSaveRequest): Promise<unknown> {
  return request.put<unknown>(`/menus/${id}`, data)
}

/** DELETE /menus/{id} —— 删除菜单（有子节点时后端会拒绝） */
export function deleteMenu(id: number): Promise<unknown> {
  return request.delete<unknown>(`/menus/${id}`)
}
