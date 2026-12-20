//! 在架构中的位置：用户管理业务逻辑。
//! 初学者先看这里：这里能看到「典型的增删改查 + 业务校验」写法：
//!   先查是否存在 → 再校验唯一性 → 再执行写入 → 最后组装 DTO 返回。
//!   业务规则（例如「用户名不能重复」「不能删除自己」）都放在这一层，
//!   路由层只负责调用。
//! 用到的 API / 关键依赖：`argon2`（密码哈希）、`repository`（数据访问）。

use crate::auth::password::hash_password;
use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::user::{
    AssignRolesRequest, CreateUserRequest, ResetPasswordRequest, UpdateUserRequest, UserDto,
    UserQuery,
};
use crate::repository;
use crate::response::PageResult;
use crate::service::auth::to_role_briefs;

/// 查询用户列表（分页）。
pub async fn list_users(
    ds: &DataSource,
    query: &UserQuery,
) -> Result<PageResult<UserDto>, AppError> {
    let total = repository::user::count_users(ds, query).await?;
    let rows = repository::user::list_users(ds, query).await?;
    let mut list = Vec::with_capacity(rows.len());
    for row in rows {
        list.push(to_dto(ds, row).await?);
    }
    Ok(PageResult::new(list, total, query.page, query.page_size))
}

/// 查询用户详情。
pub async fn get_user(ds: &DataSource, id: i64) -> Result<UserDto, AppError> {
    let row = repository::user::find_user_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_string()))?;
    to_dto(ds, row).await
}

/// 把用户行转换成 DTO（顺带补上角色列表）。
async fn to_dto(ds: &DataSource, row: repository::user::UserRow) -> Result<UserDto, AppError> {
    let roles = repository::user::list_roles_of_user(ds, row.id).await?;
    Ok(UserDto {
        id: row.id,
        username: row.username,
        nickname: row.nickname,
        email: row.email,
        phone: row.phone,
        avatar: row.avatar,
        dept_id: row.dept_id,
        dept_name: row.dept_name,
        status: row.status,
        remark: row.remark,
        last_login_at: row.last_login_at,
        created_at: row.created_at,
        roles: to_role_briefs(&roles),
    })
}

/// 新增用户。
///
/// 做什么：校验用户名 → 生成密码哈希 → 插入用户 → 分配角色。
/// 为什么密码要哈希后再存：数据库里不应该出现任何形式的明文密码。
pub async fn create_user(ds: &DataSource, request: &CreateUserRequest) -> Result<i64, AppError> {
    let username = request.username.trim();
    if username.is_empty() {
        return Err(AppError::BadRequest("用户名不能为空".to_string()));
    }
    if repository::user::find_user_by_username(ds, username)
        .await?
        .is_some()
    {
        return Err(AppError::BadRequest("用户名已存在".to_string()));
    }

    let password = request.password.clone().unwrap_or_default();
    if password.len() < 6 {
        return Err(AppError::BadRequest("密码长度不能少于 6 位".to_string()));
    }
    let password_hash = hash_password(&password)?;

    let id = repository::user::insert_user(
        ds,
        username,
        &password_hash,
        request.nickname.as_deref().unwrap_or(username),
        request.email.as_deref().unwrap_or_default(),
        request.phone.as_deref().unwrap_or_default(),
        request.avatar.as_deref().unwrap_or_default(),
        request.dept_id,
        request.status.unwrap_or(1),
        request.remark.as_deref().unwrap_or_default(),
    )
    .await?;

    if let Some(role_ids) = &request.role_ids {
        if !role_ids.is_empty() {
            repository::user::replace_user_roles(ds, id, role_ids).await?;
        }
    }
    Ok(id)
}

/// 修改用户资料。
pub async fn update_user(
    ds: &DataSource,
    id: i64,
    request: &UpdateUserRequest,
) -> Result<(), AppError> {
    let current = repository::user::find_user_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_string()))?;

    repository::user::update_user(
        ds,
        id,
        request.nickname.as_deref().unwrap_or(&current.nickname),
        request.email.as_deref().unwrap_or(&current.email),
        request.phone.as_deref().unwrap_or(&current.phone),
        request.avatar.as_deref().unwrap_or(&current.avatar),
        request.dept_id.or(current.dept_id),
        request.status.unwrap_or(current.status),
        request.remark.as_deref().unwrap_or(&current.remark),
    )
    .await?;
    Ok(())
}

/// 删除用户。
pub async fn delete_user(ds: &DataSource, id: i64) -> Result<(), AppError> {
    // 先删关联关系，再删用户本身，避免留下孤儿数据。
    repository::user::replace_user_roles(ds, id, &[]).await?;
    let deleted = repository::user::delete_user(ds, id).await?;
    if !deleted {
        return Err(AppError::NotFound("用户不存在".to_string()));
    }
    Ok(())
}

/// 重置密码。
pub async fn reset_password(
    ds: &DataSource,
    id: i64,
    request: &ResetPasswordRequest,
) -> Result<(), AppError> {
    if request.password.len() < 6 {
        return Err(AppError::BadRequest("密码长度不能少于 6 位".to_string()));
    }
    if repository::user::find_user_by_id(ds, id).await?.is_none() {
        return Err(AppError::NotFound("用户不存在".to_string()));
    }
    let hash = hash_password(&request.password)?;
    repository::user::update_password(ds, id, &hash).await?;
    Ok(())
}

/// 分配角色。
pub async fn assign_roles(
    ds: &DataSource,
    id: i64,
    request: &AssignRolesRequest,
) -> Result<(), AppError> {
    if repository::user::find_user_by_id(ds, id).await?.is_none() {
        return Err(AppError::NotFound("用户不存在".to_string()));
    }
    // 校验角色都存在，避免写进无效的角色 id。
    for role_id in &request.role_ids {
        if repository::role::find_role_by_id(ds, *role_id)
            .await?
            .is_none()
        {
            return Err(AppError::BadRequest(format!("角色不存在（id={role_id}）")));
        }
    }
    repository::user::replace_user_roles(ds, id, &request.role_ids).await?;
    Ok(())
}
