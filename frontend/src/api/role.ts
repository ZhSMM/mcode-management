/**
 * 在架构中的位置：角色相关接口（CONTRACT 7.4）。
 *
 * 初学者先看这里：
 *   - 角色的"权限"本质上就是"勾选了哪些菜单（含按钮）"；
 *   - 所以分配权限 = 先 `GET /menus/tree` 拿到整棵菜单树给用户勾选，
 *     再 `GET /roles/{id}/menus` 拿到该角色已勾选的 id 回显，
 *     最后 `PUT /roles/{id}/menus` 把新的 id 数组存回去。
 *
 * 用到的 API / 关键概念：
 *   - `menuIds` 里同时包含 M（目录）、C（菜单）、F（按钮）的 id；
 *   - 后端会据此计算该角色的 `permissions` 权限码集合。
 */
import { request } from './request'
import type {
  AssignRoleMenusRequest,
  PageResult,
  RoleListQuery,
  RoleMenusResult,
  RoleSaveRequest,
  SysRole
} from '@/types/api'

/** GET /roles —— 分页查询角色 */
export function getRoles(params: RoleListQuery): Promise<PageResult<SysRole>> {
  return request.get<PageResult<SysRole>>('/roles', { params })
}

/** GET /roles/{id}/menus —— 该角色已分配的菜单 id 列表 */
export function getRoleMenus(id: number): Promise<RoleMenusResult> {
  return request.get<RoleMenusResult>(`/roles/${id}/menus`)
}

/** POST /roles —— 新增角色 */
export function createRole(data: RoleSaveRequest): Promise<unknown> {
  return request.post<unknown>('/roles', data)
}

/** PUT /roles/{id} —— 修改角色 */
export function updateRole(id: number, data: RoleSaveRequest): Promise<unknown> {
  return request.put<unknown>(`/roles/${id}`, data)
}

/** PUT /roles/{id}/menus —— 分配菜单/权限 */
export function assignRoleMenus(id: number, data: AssignRoleMenusRequest): Promise<unknown> {
  return request.put<unknown>(`/roles/${id}/menus`, data)
}

/** DELETE /roles/{id} —— 删除角色 */
export function deleteRole(id: number): Promise<unknown> {
  return request.delete<unknown>(`/roles/${id}`)
}
