//! 在架构中的位置：角色管理业务逻辑。
//! 初学者先看这里：角色 = 权限集合。除了增删改查，这里还负责「给角色分配菜单/权限」。
//! 用到的 API / 关键依赖：`repository`（数据访问）。

use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::role::{
    AssignMenusRequest, CreateRoleRequest, RoleDto, RoleMenusResponse, RoleQuery, UpdateRoleRequest,
};
use crate::repository;
use crate::response::PageResult;

/// 把角色行转换成 DTO。
fn to_dto(row: &repository::role::RoleRow) -> RoleDto {
    RoleDto {
        id: row.id,
        role_code: row.role_code.clone(),
        role_name: row.role_name.clone(),
        status: row.status,
        remark: row.remark.clone(),
        user_count: row.user_count,
        created_at: row.created_at.clone(),
    }
}

/// 分页查询角色列表。
pub async fn list_roles(
    ds: &DataSource,
    query: &RoleQuery,
) -> Result<PageResult<RoleDto>, AppError> {
    let total = repository::role::count_roles(ds, query).await?;
    let rows = repository::role::list_roles(ds, query).await?;
    let list = rows.iter().map(to_dto).collect();
    Ok(PageResult::new(list, total, query.page, query.page_size))
}

/// 查询角色详情。
pub async fn get_role(ds: &DataSource, id: i64) -> Result<RoleDto, AppError> {
    let row = repository::role::find_role_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("角色不存在".to_string()))?;
    Ok(to_dto(&row))
}

/// 查询角色已分配的菜单 id。
pub async fn get_role_menus(ds: &DataSource, id: i64) -> Result<RoleMenusResponse, AppError> {
    if repository::role::find_role_by_id(ds, id).await?.is_none() {
        return Err(AppError::NotFound("角色不存在".to_string()));
    }
    let menu_ids = repository::role::list_menu_ids_of_role(ds, id).await?;
    Ok(RoleMenusResponse { menu_ids })
}

/// 新增角色。
pub async fn create_role(ds: &DataSource, request: &CreateRoleRequest) -> Result<i64, AppError> {
    let role_code = request.role_code.trim();
    if role_code.is_empty() || request.role_name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "角色标识和角色名称不能为空".to_string(),
        ));
    }
    if repository::role::find_role_by_code(ds, role_code)
        .await?
        .is_some()
    {
        return Err(AppError::BadRequest("角色标识已存在".to_string()));
    }
    repository::role::insert_role(
        ds,
        role_code,
        request.role_name.trim(),
        request.status.unwrap_or(1),
        request.remark.as_deref().unwrap_or_default(),
    )
    .await
}

/// 修改角色。
pub async fn update_role(
    ds: &DataSource,
    id: i64,
    request: &UpdateRoleRequest,
) -> Result<(), AppError> {
    let current = repository::role::find_role_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("角色不存在".to_string()))?;

    repository::role::update_role(
        ds,
        id,
        request.role_name.as_deref().unwrap_or(&current.role_name),
        request.status.unwrap_or(current.status),
        request.remark.as_deref().unwrap_or(&current.remark),
    )
    .await?;
    Ok(())
}

/// 删除角色。
pub async fn delete_role(ds: &DataSource, id: i64) -> Result<(), AppError> {
    let deleted = repository::role::delete_role(ds, id).await?;
    if !deleted {
        return Err(AppError::NotFound("角色不存在".to_string()));
    }
    Ok(())
}

/// 给角色分配菜单/权限。
pub async fn assign_menus(
    ds: &DataSource,
    id: i64,
    request: &AssignMenusRequest,
) -> Result<(), AppError> {
    if repository::role::find_role_by_id(ds, id).await?.is_none() {
        return Err(AppError::NotFound("角色不存在".to_string()));
    }
    for menu_id in &request.menu_ids {
        if repository::menu::find_menu_by_id(ds, *menu_id)
            .await?
            .is_none()
        {
            return Err(AppError::BadRequest(format!("菜单不存在（id={menu_id}）")));
        }
    }
    repository::role::replace_role_menus(ds, id, &request.menu_ids).await?;
    Ok(())
}
