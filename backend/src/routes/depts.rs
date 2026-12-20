//! 在架构中的位置：部门接口。
//! 初学者先看这里：部门只有一个只读接口，权限上复用「用户查询」的权限码
//!   （`system:user:list`），因为部门下拉框只出现在用户表单里；
//!   这样就不用为了一个下拉框额外在菜单表里加一条 F 类型权限记录。
//! 用到的 API / 关键依赖：`axum::extract::State`、`crate::auth::guard::RequirePerm`。

use axum::extract::State;
use axum::Json;

use crate::auth::guard::RequirePerm;
use crate::auth::permissions::PermUserList;
use crate::error::AppError;
use crate::models::dept::DeptDto;
use crate::response::ApiResponse;
use crate::service;
use crate::state::AppState;

/// `GET /api/depts`（需 `system:user:list`）。
///
/// 返回的是**扁平数组**（不是分页对象），前端拿到后按 `parentId` 自己拼树。
pub async fn list(
    State(state): State<AppState>,
    _perm: RequirePerm<PermUserList>,
) -> Result<Json<ApiResponse<Vec<DeptDto>>>, AppError> {
    let data = service::dept::list_depts(state.primary()).await?;
    Ok(Json(ApiResponse::ok(data)))
}
