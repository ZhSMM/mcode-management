/**
 * 在架构中的位置：字典相关接口（CONTRACT 7.5）。
 *
 * 初学者先看这里：
 *   - 字典分两类：**字典类型**（如 `sys_user_status`）和**字典数据**（该类型下的 1=正常、0=停用）；
 *   - `GET /dicts/{dictType}/items` 只需要登录即可访问，专门给下拉框用，
 *     页面里如果要用"状态"下拉，通常就是读这里的数据。
 *
 * 用到的 API / 关键概念：
 *   - 字典类型编码（dictType）是**业务代码**里真正保存的值，字典标签（label）是给人看的。
 */
import { request } from './request'
import type {
  DictItem,
  DictItemListQuery,
  DictItemSaveRequest,
  DictType,
  DictTypeListQuery,
  DictTypeSaveRequest,
  PageResult
} from '@/types/api'

/** GET /dict-types —— 分页查询字典类型 */
export function getDictTypes(params: DictTypeListQuery): Promise<PageResult<DictType>> {
  return request.get<PageResult<DictType>>('/dict-types', { params })
}

/** POST /dict-types —— 新增字典类型 */
export function createDictType(data: DictTypeSaveRequest): Promise<unknown> {
  return request.post<unknown>('/dict-types', data)
}

/** PUT /dict-types/{id} —— 修改字典类型 */
export function updateDictType(id: number, data: DictTypeSaveRequest): Promise<unknown> {
  return request.put<unknown>(`/dict-types/${id}`, data)
}

/** DELETE /dict-types/{id} —— 删除字典类型 */
export function deleteDictType(id: number): Promise<unknown> {
  return request.delete<unknown>(`/dict-types/${id}`)
}

/** GET /dict-items —— 分页查询字典数据（可用 dictType 过滤） */
export function getDictItems(params: DictItemListQuery): Promise<PageResult<DictItem>> {
  return request.get<PageResult<DictItem>>('/dict-items', { params })
}

/** POST /dict-items —— 新增字典数据 */
export function createDictItem(data: DictItemSaveRequest): Promise<unknown> {
  return request.post<unknown>('/dict-items', data)
}

/** PUT /dict-items/{id} —— 修改字典数据 */
export function updateDictItem(id: number, data: DictItemSaveRequest): Promise<unknown> {
  return request.put<unknown>(`/dict-items/${id}`, data)
}

/** DELETE /dict-items/{id} —— 删除字典数据 */
export function deleteDictItem(id: number): Promise<unknown> {
  return request.delete<unknown>(`/dict-items/${id}`)
}

/** GET /dicts/{dictType}/items —— 按类型取启用中的字典项（下拉框用） */
export function getDictItemsByType(dictType: string): Promise<DictItem[]> {
  return request.get<DictItem[]>(`/dicts/${encodeURIComponent(dictType)}/items`)
}
