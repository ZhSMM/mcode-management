//! 在架构中的位置：监控大屏接口。
//! 初学者先看这里：大屏只有一个接口，一次返回整屏需要的所有数据。
//!   权限码复用「首页」的 `dashboard:view`——大屏和首页是同一类只读看板。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::RequirePerm;
use crate::auth::permissions::PermDashboardView;
use crate::error::AppError;
use crate::models::screen::ScreenOverview;
use crate::response::ApiResponse;
use crate::service;
use crate::state::AppState;

/// `GET /api/screen/overview`（需 `dashboard:view`）。
pub async fn overview(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDashboardView>,
) -> Result<Json<ApiResponse<ScreenOverview>>, AppError> {
    let data = service::screen::overview(&state).await?;
    Ok(Json(ApiResponse::ok(data)))
}
