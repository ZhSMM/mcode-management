/**
 * 在架构中的位置：认证相关接口（CONTRACT 7.1）。
 *
 * 初学者先看这里：
 *   - `login()`：POST /auth/login，成功后返回 token + 用户信息 + 角色 + 权限码；
 *   - `logout()`：POST /auth/logout，后端只是"记录一下"，真正清 token 是前端做的；
 *   - `getProfile()`：GET /auth/profile，刷新页面后用它把用户信息、角色、权限重新拉回来。
 *
 * 用到的 API / 关键概念：
 *   - 请求体统一用 `{ username, password }`，不要传多余字段；
 *   - 权限码 `*` 表示"全部权限"，前端看到它就当作超级管理员。
 */
import { request } from './request'
import type { LoginRequest, LoginResult, ProfileResult } from '@/types/api'

/** 登录 */
export function login(data: LoginRequest): Promise<LoginResult> {
  return request.post<LoginResult>('/auth/login', data)
}

/** 退出登录（后端返回 ok，真正清 token 由前端 store 负责） */
export function logout(): Promise<unknown> {
  return request.post<unknown>('/auth/logout', undefined, { silent: true })
}

/** 获取当前登录用户的资料 + 角色 + 权限码 */
export function getProfile(): Promise<ProfileResult> {
  return request.get<ProfileResult>('/auth/profile')
}
