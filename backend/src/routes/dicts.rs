//! 在架构中的位置：字典接口（字典类型 + 字典项 + 按类型取下拉选项）。
//! 初学者先看这里：`GET /api/dicts/{dict_type}/items` 只需要登录，
//!   因为前端下拉框任何登录用户都要用；管理接口则需要 `system:dict:*` 权限。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::{CurrentUser, RequirePerm};
use crate::auth::permissions::{PermDictCreate, PermDictDelete, PermDictList, PermDictUpdate};
use crate::error::AppError;
use crate::models::dict::{
    CreateDictItemRequest, CreateDictTypeRequest, DictItemDto, DictItemQuery, DictTypeDto,
    DictTypeQuery, UpdateDictItemRequest, UpdateDictTypeRequest,
};
use crate::response::{ApiJson, ApiPath, ApiQuery, ApiResponse, PageResult};
use crate::service;
use crate::state::AppState;

/// `GET /api/dict-types`（需 `system:dict:list`）。
pub async fn list_types(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictList>,
    ApiQuery(query): ApiQuery<DictTypeQuery>,
) -> Result<Json<ApiResponse<PageResult<DictTypeDto>>>, AppError> {
    let data = service::dict::list_dict_types(state.primary(), &query).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `POST /api/dict-types`（需 `system:dict:create`）。
pub async fn create_type(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictCreate>,
    ApiJson(request): ApiJson<CreateDictTypeRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let id = service::dict::create_dict_type(state.primary(), &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::json!({ "id": id }))))
}

/// `PUT /api/dict-types/{id}`（需 `system:dict:update`）。
pub async fn update_type(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictUpdate>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<UpdateDictTypeRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::dict::update_dict_type(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `DELETE /api/dict-types/{id}`（需 `system:dict:delete`）。
pub async fn delete_type(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictDelete>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::dict::delete_dict_type(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `GET /api/dict-items`（需 `system:dict:list`）。
pub async fn list_items(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictList>,
    ApiQuery(query): ApiQuery<DictItemQuery>,
) -> Result<Json<ApiResponse<PageResult<DictItemDto>>>, AppError> {
    let data = service::dict::list_dict_items(state.primary(), &query).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `POST /api/dict-items`（需 `system:dict:create`）。
pub async fn create_item(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictCreate>,
    ApiJson(request): ApiJson<CreateDictItemRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let id = service::dict::create_dict_item(state.primary(), &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::json!({ "id": id }))))
}

/// `PUT /api/dict-items/{id}`（需 `system:dict:update`）。
pub async fn update_item(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictUpdate>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<UpdateDictItemRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::dict::update_dict_item(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `DELETE /api/dict-items/{id}`（需 `system:dict:delete`）。
pub async fn delete_item(
    State(state): State<AppState>,
    _perm: RequirePerm<PermDictDelete>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::dict::delete_dict_item(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `GET /api/dicts/{dict_type}/items`（需登录）。
///
/// 做什么：按字典类型取**启用中**的数据项，前端下拉框直接用。
pub async fn items_by_type(
    State(state): State<AppState>,
    _user: CurrentUser,
    ApiPath(dict_type): ApiPath<String>,
) -> Result<Json<ApiResponse<Vec<DictItemDto>>>, AppError> {
    let data = service::dict::list_enabled_items(state.primary(), &dict_type).await?;
    Ok(Json(ApiResponse::ok(data)))
}
