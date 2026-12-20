//! 在架构中的位置：仪表盘模块的响应模型。
//! 初学者先看这里：首页统计卡片的数据结构。注意 `recentOperationLogs` 来自 **analytics 数据源**，
//!   其余计数来自 primary 数据源——一次响应里跨越了两个数据源。
//! 用到的 API / 关键依赖：`serde`。

use serde::Serialize;

use crate::models::operation_log::OperationLogDto;

/// 仪表盘汇总响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    /// 用户总数。
    pub user_count: i64,
    /// 角色总数。
    pub role_count: i64,
    /// 菜单总数。
    pub menu_count: i64,
    /// 部门总数。
    pub dept_count: i64,
    /// 字典类型总数。
    pub dict_count: i64,
    /// 参数总数。
    pub config_count: i64,
    /// 最近的操作日志（来自 analytics 数据源）。
    pub recent_operation_logs: Vec<OperationLogDto>,
}
