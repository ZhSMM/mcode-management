/**
 * 在架构中的位置：参数配置相关接口（CONTRACT 7.6）。
 *
 * 初学者先看这里：
 *   参数配置就是"键值对 + 描述"，例如：
 *     config_key = sys.index.title, config_value = MCode 管理框架, config_name = 首页标题
 *   前端一般不直接用它渲染页面（那是后端模板的事），这里实现一个标准的管理页。
 */
import { request } from './request'
import type { ConfigListQuery, ConfigSaveRequest, PageResult, SysConfig } from '@/types/api'

/** GET /configs —— 分页查询参数 */
export function getConfigs(params: ConfigListQuery): Promise<PageResult<SysConfig>> {
  return request.get<PageResult<SysConfig>>('/configs', { params })
}

/** POST /configs —— 新增参数 */
export function createConfig(data: ConfigSaveRequest): Promise<unknown> {
  return request.post<unknown>('/configs', data)
}

/** PUT /configs/{id} —— 修改参数 */
export function updateConfig(id: number, data: ConfigSaveRequest): Promise<unknown> {
  return request.put<unknown>(`/configs/${id}`, data)
}

/** DELETE /configs/{id} —— 删除参数 */
export function deleteConfig(id: number): Promise<unknown> {
  return request.delete<unknown>(`/configs/${id}`)
}
