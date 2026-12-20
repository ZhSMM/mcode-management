//! 在架构中的位置：监控大屏模块的响应模型。
//! 初学者先看这里：大屏一次要展示很多块内容，如果每个图表单独调一个接口，
//!   页面就会发出十几个请求。这里把**所有指标打包成一个响应**返回，
//!   前端一次请求就能填满整屏 —— 这是大屏类页面的通行做法。
//! 用到的 API / 关键依赖：`serde`。
//!
//! 数据来源分两类（页面上会标注出来）：
//!   - **真实数据**：用户数、请求总数、错误率、平均耗时、模块排行、操作日志
//!     —— 全部来自 analytics 数据源里的 `operation_log` 表，是系统跑出来的真实记录；
//!   - **模拟数据**：趋势曲线、地区分布、告警列表、服务状态
//!     —— 由后端用「确定性伪随机」生成，用来演示图表组件。

use serde::Serialize;

use crate::models::operation_log::OperationLogDto;

/// 大屏总览响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenOverview {
    /// 数据生成时间（前端显示「数据更新时间」）。
    pub updated_at: String,
    /// 顶部核心指标。
    pub totals: ScreenTotals,
    /// 趋势折线图。
    pub trend: TrendData,
    /// 模块排行（横向柱状图）。
    pub ranking: RankingData,
    /// 请求方式分布（饼图）。
    pub distribution: DistributionData,
    /// 地区分布（雷达图 / 地图列表）。
    pub regions: Vec<RegionItem>,
    /// 实时告警列表。
    pub alerts: Vec<AlertItem>,
    /// 服务健康状态列表。
    pub services: Vec<ServiceItem>,
    /// 最近操作日志（真实数据，来自 analytics 数据源）。
    pub logs: Vec<OperationLogDto>,
}

/// 顶部核心指标。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTotals {
    /// 在线用户数（真实：最近日志里出现过的不同用户名）。
    pub online_users: i64,
    /// 请求总数（真实：operation_log 总行数）。
    pub total_requests: i64,
    /// 错误率百分比（真实：失败请求占比）。
    pub error_rate: f64,
    /// 平均响应耗时（毫秒，真实：最近若干条日志的平均值）。
    pub avg_response_ms: i64,
    /// CPU 占用率百分比（模拟）。
    pub cpu_usage: f64,
    /// 内存占用率百分比（模拟）。
    pub memory_usage: f64,
    /// 系统运行时长（小时，模拟）。
    pub uptime_hours: i64,
}

/// 趋势图数据。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendData {
    /// X 轴标签（小时）。
    pub labels: Vec<String>,
    /// 访问量序列。
    pub visits: Vec<i64>,
    /// 错误数序列。
    pub errors: Vec<i64>,
}

/// 排行数据（横向柱状图）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankingData {
    /// 名称（模块名）。
    pub names: Vec<String>,
    /// 数值。
    pub values: Vec<i64>,
}

/// 占比分布数据（饼图 / 环图）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistributionData {
    /// 名称（HTTP 方法）。
    pub names: Vec<String>,
    /// 数值。
    pub values: Vec<i64>,
}

/// 地区分布项。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionItem {
    /// 地区名称。
    pub name: String,
    /// 访问量。
    pub value: i64,
    /// 占比百分比。
    pub rate: f64,
}

/// 告警项。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertItem {
    /// 告警 id。
    pub id: i64,
    /// 级别：critical（严重）/ warning（警告）/ info（提示）。
    pub level: String,
    /// 告警标题。
    pub title: String,
    /// 来源模块。
    pub source: String,
    /// 发生时间。
    pub time: String,
}

/// 服务状态项。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceItem {
    /// 服务名。
    pub name: String,
    /// 状态：up（正常）/ warn（预警）/ down（故障）。
    pub status: String,
    /// 每秒请求数。
    pub qps: i64,
    /// 平均响应耗时（毫秒）。
    pub response_ms: i64,
    /// 可用率百分比。
    pub uptime: f64,
}
