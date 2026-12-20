//! 在架构中的位置：参数配置接口。
//! 初学者先看这里：这是最标准的 CRUD 模块，可以当作模板照抄其它模块。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::RequirePerm;
use crate::auth::permissions::{
    PermConfigCreate, PermConfigDelete, PermConfigList, PermConfigUpdate,
};
use crate::error::AppError;
use crate::models::config::{ConfigDto, ConfigQuery, CreateConfigRequest, UpdateConfigRequest};
use crate::response::{ApiJson, ApiPath, ApiQuery, ApiResponse, PageResult};
use crate::service;
use crate::state::AppState;

/// `GET /api/configs`（需 `system:config:list`）。
pub async fn list(
    State(state): State<AppState>,
    _perm: RequirePerm<PermConfigList>,
    ApiQuery(query): ApiQuery<ConfigQuery>,
) -> Result<Json<ApiResponse<PageResult<ConfigDto>>>, AppError> {
    let data = service::config::list_configs(state.primary(), &query).await?;
    Ok(Json(ApiResponse::ok(data)))
}

/// `POST /api/configs`（需 `system:config:create`）。
pub async fn create(
    State(state): State<AppState>,
    _perm: RequirePerm<PermConfigCreate>,
    ApiJson(request): ApiJson<CreateConfigRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let id = service::config::create_config(state.primary(), &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::json!({ "id": id }))))
}

/// `PUT /api/configs/{id}`（需 `system:config:update`）。
pub async fn update(
    State(state): State<AppState>,
    _perm: RequirePerm<PermConfigUpdate>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(request): ApiJson<UpdateConfigRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::config::update_config(state.primary(), id, &request).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}

/// `DELETE /api/configs/{id}`（需 `system:config:delete`）。
pub async fn delete(
    State(state): State<AppState>,
    _perm: RequirePerm<PermConfigDelete>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    service::config::delete_config(state.primary(), id).await?;
    Ok(Json(ApiResponse::ok(serde_json::Value::Null)))
}
