//! 在架构中的位置：仪表盘接口（首页统计卡片）。
//! 初学者先看这里：一次请求会同时读 primary（计数）与 analytics（操作日志）两个数据源。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::CurrentUser`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::CurrentUser;
use crate::error::AppError;
use crate::models::dashboard::DashboardSummary;
use crate::response::ApiResponse;
use crate::service;
use crate::state::AppState;

/// `GET /api/dashboard/summary`（需登录）。
pub async fn summary(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> Result<Json<ApiResponse<DashboardSummary>>, AppError> {
    let data = service::dashboard::summary(&state).await?;
    Ok(Json(ApiResponse::ok(data)))
}
