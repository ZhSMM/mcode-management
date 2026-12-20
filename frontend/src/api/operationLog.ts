/**
 * 在架构中的位置：操作日志接口（CONTRACT 7.8）。
 *
 * 初学者先看这里：
 *   操作日志来自 **analytics 数据源**（另一个 SQLite 库），用于演示跨数据源读写。
 *   首页只展示最近几条（随 summary 一起返回），本模块用于独立分页查询。
 */
import { request } from './request'
import type { OperationLog, OperationLogListQuery, PageResult } from '@/types/api'

/** GET /operation-logs —— 分页查询操作日志 */
export function getOperationLogs(params: OperationLogListQuery): Promise<PageResult<OperationLog>> {
  return request.get<PageResult<OperationLog>>('/operation-logs', { params })
}
