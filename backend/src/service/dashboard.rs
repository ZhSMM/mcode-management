//! 在架构中的位置：仪表盘业务逻辑（首页统计卡片）。
//! 初学者先看这里：一次仪表盘请求会**同时访问两个数据源**——
//!   用户/角色/菜单/部门/字典/参数的计数来自 primary，操作日志来自 analytics。
//!   这是本项目演示「多数据源」的地方。
//! 用到的 API / 关键依赖：`repository`（数据访问）、`crate::state::AppState`（数据源注册表）。

use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::dashboard::DashboardSummary;
use crate::models::operation_log::OperationLogDto;
use crate::repository;
use crate::state::AppState;

/// 统计最近多少条操作日志展示在首页。
const RECENT_LOG_LIMIT: i64 = 10;

/// 生成仪表盘汇总数据。
pub async fn summary(state: &AppState) -> Result<DashboardSummary, AppError> {
    let primary: &DataSource = state.registry.primary();

    let user_count =
        repository::user::count_users(primary, &crate::models::user::UserQuery::default()).await?;
    let role_count =
        repository::role::count_roles(primary, &crate::models::role::RoleQuery::default()).await?;
    let menu_count = repository::menu::count_menus(primary).await?;
    let dept_count = repository::dept::count_depts(primary).await?;
    let dict_count = repository::dict::count_dict_types_total(primary).await?;
    let config_count = repository::config::count_configs_total(primary).await?;

    // 操作日志在 analytics 数据源；没有配置 analytics 时就返回空列表，不影响首页。
    let mut recent_operation_logs: Vec<OperationLogDto> = Vec::new();
    if let Some(analytics) = state.registry.get("analytics") {
        let rows =
            repository::operation_log::list_recent_operation_logs(analytics, RECENT_LOG_LIMIT)
                .await?;
        recent_operation_logs = rows
            .into_iter()
            .map(|row| OperationLogDto {
                id: row.id,
                username: row.username,
                module: row.module,
                action: row.action,
                method: row.method,
                path: row.path,
                ip: row.ip,
                params: row.params,
                success: row.success,
                duration_ms: row.duration_ms,
                created_at: row.created_at,
            })
            .collect();
    }

    Ok(DashboardSummary {
        user_count,
        role_count,
        menu_count,
        dept_count,
        dict_count,
        config_count,
        recent_operation_logs,
    })
}
