//! 在架构中的位置：角色管理接口（含「给角色分配菜单/权限」）。
//! 初学者先看这里：角色决定了用户能看到哪些菜单、能用哪些按钮。
//!   `PUT /api/roles/{id}/menus` 提交菜单 id 数组，服务端整体覆盖该角色的授权。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::RequirePerm;
use crate::auth::permissions::{
    PermRoleAssign, PermRoleCreate, PermRoleDelete, PermRoleList, PermRoleUpdate,
};
use crate::error::AppError;
use crate::models::role::{
    AssignMenusRequest, CreateRoleRequest, RoleDto, RoleMenusResponse, RoleQuery, UpdateRoleRequest,
};
use crate::response::{ApiJson, ApiPath, ApiQuery, ApiResponse, PageResult};
use crate::service;
use crate::state::AppState;

/// `GET /api/roles`（需 `system:role:list`）。
pub async fn list(
    State(state): State<AppState>,
    _perm: RequirePerm<PermRoleList>,
    ApiQuery(query): ApiQuery<RoleQuery>,
) -> Result<Json<ApiResponse<PageResult<RoleDto>>>, AppError> {
    let data = service::role::list_roles(state.primary(), &query).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `GET /api/roles/{id}/menus`（需 `system:role:list`）。
pub async fn menus(
    State(state): State<AppState>,
    _perm: RequirePerm<PermRoleList>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<RoleMenusResponse>>, AppError> {
    let data = service::role::get_role_menus(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `POST /api/roles`（需 `system:role:create`）。
pub async fn create(
    State(state): State<AppState>,
    _perm: RequirePerm<PermRoleCreate>,
    ApiJson(request): ApiJson<CreateRoleRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let id = service::role::create_role(state.primary(), &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::json!({ "id": id }))))
}

/// `PUT /api/roles/{id}`（需 `system:role:update`）。
pub async fn update(
    State(state): State<AppState>,
    _perm: RequirePerm<PermRoleUpdate>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<UpdateRoleRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::role::update_role(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `PUT /api/roles/{id}/menus`（需 `system:role:assign`）。
pub async fn assign_menus(
    State(state): State<AppState>,
    _perm: RequirePerm<PermRoleAssign>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<AssignMenusRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::role::assign_menus(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `DELETE /api/roles/{id}`（需 `system:role:delete`）。
pub async fn delete(
    State(state): State<AppState>,
    _perm: RequirePerm<PermRoleDelete>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::role::delete_role(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}
