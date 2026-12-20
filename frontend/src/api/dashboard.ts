/**
 * 在架构中的位置：仪表盘接口（CONTRACT 7.7）。
 *
 * 初学者先看这里：
 *   首页的统计卡片数据全部由后端一次算好返回（前端不需要自己调 6 个列表接口去数），
 *   这样首页只需要 1 个 HTTP 请求，加载更快。
 */
import { request } from './request'
import type { DashboardSummary } from '@/types/api'

/** GET /dashboard/summary —— 首页统计卡片 + 最近操作日志 */
export function getDashboardSummary(): Promise<DashboardSummary> {
  return request.get<DashboardSummary>('/dashboard/summary')
}
