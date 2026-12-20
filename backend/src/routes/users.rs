//! 在架构中的位置：用户管理接口。
//! 初学者先看这里：所有写操作都带 `_perm: RequirePerm<...>` 提取器，
//!   它会在**服务端**校验权限码，权限不足直接返回 403。
//!   注意：Axum 会按处理器参数顺序调用提取器，所以 `RequirePerm` 应该放在
//!   其它「会失败的提取器」前面，才能保证权限不足时不会先暴露出别的错误。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::RequirePerm;
use crate::auth::permissions::{
    PermUserCreate, PermUserDelete, PermUserList, PermUserResetPassword, PermUserUpdate,
};
use crate::error::AppError;
use crate::models::user::{
    AssignRolesRequest, CreateUserRequest, ResetPasswordRequest, UpdateUserRequest, UserDto,
    UserQuery,
};
use crate::response::{ApiJson, ApiPath, ApiQuery, ApiResponse, PageResult};
use crate::service;
use crate::state::AppState;

/// `GET /api/users`（需 `system:user:list`）。
pub async fn list(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserList>,
    ApiQuery(query): ApiQuery<UserQuery>,
) -> Result<Json<ApiResponse<PageResult<UserDto>>>, AppError> {
    let data = service::user::list_users(state.primary(), &query).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `GET /api/users/{id}`（需 `system:user:list`）。
pub async fn detail(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserList>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<UserDto>>, AppError> {
    let data = service::user::get_user(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `POST /api/users`（需 `system:user:create`）。
pub async fn create(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserCreate>,
    ApiJson(request): ApiJson<CreateUserRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let id = service::user::create_user(state.primary(), &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::json!({ "id": id }))))
}

/// `PUT /api/users/{id}`（需 `system:user:update`）。
pub async fn update(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserUpdate>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<UpdateUserRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::user::update_user(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `PUT /api/users/{id}/password`（需 `system:user:reset-password`）。
pub async fn reset_password(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserResetPassword>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<ResetPasswordRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::user::reset_password(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `PUT /api/users/{id}/roles`（需 `system:user:update`）。
pub async fn assign_roles(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserUpdate>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<AssignRolesRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::user::assign_roles(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `DELETE /api/users/{id}`（需 `system:user:delete`）。
pub async fn delete(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserDelete>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::user::delete_user(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}
