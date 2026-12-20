/**
 * 在架构中的位置：监控大屏的后端接口封装。
 *
 * 初学者先看这里：
 *   大屏只需要**一个**接口 `/api/screen/overview` 就能填满整屏，
 *   因为后端把顶部指标、趋势、排行、告警、服务状态全打包在一起了。
 *   如果每个图表各调一个接口，打开大屏就会发出十几个请求，慢且容易乱序。
 *
 * 用到的 API / 关键概念：
 *   - `request.get`：axios 实例的封装（见 src/api/request.ts）；
 *   - 权限码复用 `dashboard:view`，和首页一致。
 */
import { request } from './request'
import type { ScreenOverview } from '@/types/api'

/** GET /api/screen/overview —— 大屏全量数据 */
export function getScreenOverview(): Promise<ScreenOverview> {
  return request.get<ScreenOverview>('/screen/overview')
}
