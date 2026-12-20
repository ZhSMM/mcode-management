/**
 * 在架构中的位置：用户相关接口（CONTRACT 7.3）。
 *
 * 初学者先看这里：
 *   - 列表接口是分页的，查询参数拼在 `params` 里（等价于 URL 上的 ?page=1&pageSize=10）；
 *   - 新增（POST）带密码，修改（PUT）**不带**密码 —— 密码只能通过
 *     `PUT /users/{id}/password` 单独重置，这样语义更清晰、也更安全。
 *
 * 用到的 API / 关键概念：
 *   - `roleIds` 用于「分配角色」接口：传的是角色 id 数组，不是角色名。
 */
import { request } from './request'
import type {
  AssignUserRolesRequest,
  PageResult,
  ResetPasswordRequest,
  SysUser,
  UserCreateRequest,
  UserListQuery,
  UserUpdateRequest
} from '@/types/api'

/** GET /users —— 分页查询用户 */
export function getUsers(params: UserListQuery): Promise<PageResult<SysUser>> {
  return request.get<PageResult<SysUser>>('/users', { params })
}

/** GET /users/{id} —— 用户详情 */
export function getUser(id: number): Promise<SysUser> {
  return request.get<SysUser>(`/users/${id}`)
}

/** POST /users —— 新增用户 */
export function createUser(data: UserCreateRequest): Promise<unknown> {
  return request.post<unknown>('/users', data)
}

/** PUT /users/{id} —— 修改用户（不含密码） */
export function updateUser(id: number, data: UserUpdateRequest): Promise<unknown> {
  return request.put<unknown>(`/users/${id}`, data)
}

/** PUT /users/{id}/password —— 重置密码 */
export function resetPassword(id: number, data: ResetPasswordRequest): Promise<unknown> {
  return request.put<unknown>(`/users/${id}/password`, data)
}

/** PUT /users/{id}/roles —— 分配角色 */
export function assignUserRoles(id: number, data: AssignUserRolesRequest): Promise<unknown> {
  return request.put<unknown>(`/users/${id}/roles`, data)
}

/** DELETE /users/{id} —— 删除用户 */
export function deleteUser(id: number): Promise<unknown> {
  return request.delete<unknown>(`/users/${id}`)
}
