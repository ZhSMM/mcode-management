//! 在架构中的位置：菜单与动态路由接口。
//! 初学者先看这里：`/api/menus/routes` 是前端「动态路由」的数据来源，
//!   前端拿到后用 `router.addRoute` 注册，再据此渲染侧边栏。
//!   其余接口是菜单管理页的增删改查，需要 `system:menu:*` 权限码。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::{CurrentUser, RequirePerm};
use crate::auth::permissions::{PermMenuCreate, PermMenuDelete, PermMenuList, PermMenuUpdate};
use crate::error::AppError;
use crate::models::menu::{
    CreateMenuRequest, MenuDto, MenuQuery, MenuTreeNode, RouteNode, UpdateMenuRequest,
};
use crate::response::{ApiJson, ApiPath, ApiQuery, ApiResponse};
use crate::service;
use crate::state::AppState;

/// `GET /api/menus/routes`（需登录）。
///
/// 做什么：返回当前用户可访问的路由树。
/// 为什么只需要登录就能调：菜单本身就是按当前用户的角色过滤过的，
///   用户能看到的只有自己有权限的菜单。
pub async fn routes(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<ApiResponse<Vec<RouteNode>>>, AppError> {
    let data = service::menu::user_route_tree(state.primary(), &user).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `GET /api/menus`（需 `system:menu:list`）。
///
/// 做什么：菜单扁平列表，支持 `?keyword=&status=`。
pub async fn list(
    State(state): State<AppState>,
    _perm: RequirePerm<PermMenuList>,
    ApiQuery(query): ApiQuery<MenuQuery>,
) -> Result<Json<ApiResponse<Vec<MenuDto>>>, AppError> {
    let data = service::menu::list_menus(state.primary(), &query).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `GET /api/menus/tree`（需 `system:menu:list`）。
///
/// 做什么：菜单树（含按钮），供角色分配页勾选。
pub async fn tree(
    State(state): State<AppState>,
    _perm: RequirePerm<PermMenuList>,
) -> Result<Json<ApiResponse<Vec<MenuTreeNode>>>, AppError> {
    let data = service::menu::menu_tree(state.primary()).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `POST /api/menus`（需 `system:menu:create`）。
pub async fn create(
    State(state): State<AppState>,
    _perm: RequirePerm<PermMenuCreate>,
    ApiJson(request): ApiJson<CreateMenuRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let id = service::menu::create_menu(state.primary(), &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::json!({ "id": id }))))
}

/// `PUT /api/menus/{id}`（需 `system:menu:update`）。
pub async fn update(
    State(state): State<AppState>,
    _perm: RequirePerm<PermMenuUpdate>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<UpdateMenuRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::menu::update_menu(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `DELETE /api/menus/{id}`（需 `system:menu:delete`）。
pub async fn delete(
    State(state): State<AppState>,
    _perm: RequirePerm<PermMenuDelete>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::menu::delete_menu(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}
