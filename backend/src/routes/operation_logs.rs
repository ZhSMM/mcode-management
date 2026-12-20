//! 在架构中的位置：操作日志查询接口。
//! 初学者先看这里：数据来自 **analytics 数据源**，与业务表不在同一个库。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::RequirePerm;
use crate::auth::permissions::PermLogList;
use crate::error::AppError;
use crate::models::operation_log::{OperationLogDto, OperationLogQuery};
use crate::repository;
use crate::response::{ApiQuery, ApiResponse, PageResult};
use crate::state::AppState;

/// `GET /api/operation-logs`（需 `system:log:list`）。
///
/// 做什么：从 analytics 数据源分页查询操作日志。
/// 为什么单独指定数据源：操作日志表不在 primary 库里，
///   所以这里不能用 `state.primary()`，必须显式取 `analytics`。
pub async fn list(
    State(state): State<AppState>,
    _perm: RequirePerm<PermLogList>,
    ApiQuery(query): ApiQuery<OperationLogQuery>,
) -> Result<Json<ApiResponse<PageResult<OperationLogDto>>>, AppError> {
    let analytics = state
        .registry
        .get("analytics")
        .ok_or_else(|| AppError::Internal("analytics 数据源未配置".to_string()))?;

    let total = repository::operation_log::count_operation_logs(analytics, &query).await?;
    let rows = repository::operation_log::list_operation_logs(analytics, &query).await?;
    let list: Vec<OperationLogDto> = rows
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

    Ok(Json(ApiResponse::ok(PageResult::new(
        list,
        total,
        query.page,
        query.page_size,
    ))))
}
