//! 在架构中的位置：认证相关的业务逻辑（登录、当前用户信息）。
//! 初学者先看这里：登录流程是「查用户 → 校验密码 → 算权限 → 签 Token → 记录登录时间」。
//!   注意错误提示的措辞：账号不存在和密码错误都返回同一句「账号或密码错误」，
//!   这样攻击者无法通过提示语判断某个账号是否存在（防止账号枚举）。
//! 用到的 API / 关键依赖：`argon2`（校验密码）、`jsonwebtoken`（签发 Token，通过 auth::jwt）。

use crate::auth::guard::{compute_permissions, CurrentUser};
use crate::auth::jwt::issue_token;
use crate::auth::password::verify_password;
use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::auth::{LoginRequest, LoginResponse, ProfileResponse, RoleBrief, UserBrief};
use crate::repository;
use crate::state::AppState;

/// 登录。
///
/// 做什么：校验账号密码 → 计算角色与权限 → 签发 Token → 更新最后登录时间 → 组装响应。
/// 为什么每一步都查数据库：权限和账号状态都可能刚刚被别人改过，
///   每次请求都重新计算虽然多一次查询，但保证权限变更立即生效。
pub async fn login(state: &AppState, request: &LoginRequest) -> Result<LoginResponse, AppError> {
    let ds = state.registry.primary();
    let username = request.username.trim();

    if username.is_empty() || request.password.is_empty() {
        return Err(AppError::BadRequest("请输入账号和密码".to_string()));
    }

    let user = repository::user::find_user_by_username(ds, username)
        .await?
        .ok_or_else(|| AppError::Unauthorized("账号或密码错误".to_string()))?;

    if user.status != 1 {
        return Err(AppError::Unauthorized(
            "账号已被停用，请联系管理员".to_string(),
        ));
    }

    if !verify_password(&request.password, &user.password_hash) {
        return Err(AppError::Unauthorized("账号或密码错误".to_string()));
    }

    let roles = repository::user::list_roles_of_user(ds, user.id).await?;
    let role_codes: Vec<String> = roles.iter().map(|r| r.role_code.clone()).collect();
    let menu_permissions = repository::user::list_permissions_of_user(ds, user.id).await?;
    let permissions = compute_permissions(&role_codes, &menu_permissions);

    let (token, expires_in) = issue_token(
        &state.config.jwt_secret,
        state.config.jwt_expires_in,
        user.id,
        &user.username,
    )?;

    repository::user::touch_last_login(ds, user.id).await?;

    Ok(LoginResponse {
        token,
        token_type: "Bearer".to_string(),
        expires_in,
        user: UserBrief {
            id: user.id,
            username: user.username,
            nickname: user.nickname,
            avatar: user.avatar,
            dept_id: user.dept_id,
            dept_name: user.dept_name,
        },
        roles: role_codes,
        permissions,
    })
}

/// 查询当前登录用户的完整信息（`GET /api/auth/profile`）。
///
/// 做什么：重新查一次数据库，保证前端刷新页面时拿到的是最新权限。
pub async fn profile(ds: &DataSource, current: &CurrentUser) -> Result<ProfileResponse, AppError> {
    let user = repository::user::find_user_by_id(ds, current.id)
        .await?
        .ok_or_else(|| AppError::NotFound("用户不存在".to_string()))?;

    Ok(ProfileResponse {
        user: UserBrief {
            id: user.id,
            username: user.username,
            nickname: user.nickname,
            avatar: user.avatar,
            dept_id: user.dept_id,
            dept_name: user.dept_name,
        },
        roles: current.roles.clone(),
        permissions: current.permissions.clone(),
    })
}

/// 把角色行转换成简要信息（用户详情里要显示角色）。
pub fn to_role_briefs(roles: &[repository::role::RoleRow]) -> Vec<RoleBrief> {
    roles
        .iter()
        .map(|role| RoleBrief {
            id: role.id,
            role_code: role.role_code.clone(),
            role_name: role.role_name.clone(),
        })
        .collect()
}
