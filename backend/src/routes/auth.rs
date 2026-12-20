//! 在架构中的位置：认证接口（登录 / 退出 / 当前用户信息）。
//! 初学者先看这里：登录是**唯一公开**的业务接口；退出与个人信息都需要带 Token。
//!   处理器本身很薄——解析入参、调用 service、组装响应。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::response::ApiJson`、
//!   `crate::auth::guard::CurrentUser`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::CurrentUser;
use crate::error::AppError;
use crate::models::auth::{LoginRequest, LoginResponse, ProfileResponse};
use crate::response::{ApiJson, ApiResponse};
use crate::service;
use crate::state::AppState;

/// `POST /api/auth/login`（公开）。
///
/// 做什么：校验账号密码 → 返回 Token + 用户信息 + 角色 + 权限码。
/// 为什么失败返回 401：契约要求登录失败用 401 + 中文提示，前端直接展示 message。
pub async fn login(
    State(state): State<AppState>,
    ApiJson(request): ApiJson<LoginRequest>,
) -> Result<Json<ApiResponse<LoginResponse>>, AppError> {
    let data = service::auth::login(&state, &request).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `POST /api/auth/logout`（需登录）。
///
/// 做什么：直接返回 ok。
/// 为什么不需要服务端「注销」：JWT 是无状态的，服务端没有 Token 黑名单；
///   前端清掉本地 Token 即可。真正的强制失效需要引入 Redis 黑名单，本项目不做。
pub async fn logout(_user: CurrentUser) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    Ok(Json(ApiResponse::ok(
        serde_json::json!({ "message": "已退出登录" }),
    )))
}

/// `GET /api/auth/profile`（需登录）。
///
/// 做什么：返回当前用户信息 + 角色 + 权限码（前端刷新页面时用）。
pub async fn profile(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<ApiResponse<ProfileResponse>>, AppError> {
    let data = service::auth::profile(state.primary(), &user).await?;
    Ok(Json(ApiResponse::ok(data)))
}
