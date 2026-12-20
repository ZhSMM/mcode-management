//! 在架构中的位置：请求守卫——把「当前登录人 + 权限码集合」注入请求，并做服务端权限校验。
//! 初学者先看这里：前端隐藏按钮只是「体验」，**真正的安全必须由服务端保证**。
//!   本文件提供两个 Axum 提取器（extractor）：
//!   - `CurrentUser`：只要登录就能用，处理器里可以拿到 `user.id`、`user.username`；
//!   - `RequirePerm<P>`：除了登录，还必须拥有 P 指定的权限码，否则返回 403。
//!   Axum 会按处理器参数顺序依次调用提取器，所以处理器写成
//!   `async fn create(State(s): State<AppState>, _p: RequirePerm<PermUserCreate>, ...)` 即可。
//! 用到的 API / 关键依赖：`axum::extract::FromRequestParts`、`axum::http::request::Parts`、
//!   `axum::http::HeaderMap`。
//!
//! 契约对应：CONTRACT.md 第 7 节「标注『权限』的接口，后端必须做服务端权限校验」、第 8 节权限码规则。

use std::collections::HashSet;
use std::marker::PhantomData;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde::Serialize;

use crate::auth::jwt::decode_token;
use crate::auth::permissions::PermissionCode;
use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::repository;
use crate::state::AppState;

/// 当前登录用户及其权限集合。
#[derive(Debug, Clone, Serialize)]
pub struct CurrentUser {
    /// 用户 id。
    pub id: i64,
    /// 登录账号。
    pub username: String,
    /// 昵称。
    pub nickname: String,
    /// 角色码列表，例如 `["admin"]`。
    pub roles: Vec<String>,
    /// 权限码列表；超级管理员是 `["*"]`。
    pub permissions: Vec<String>,
}

impl CurrentUser {
    /// 判断是否拥有某个权限码。
    ///
    /// 做什么：拥有 `*` 表示全部放行；否则要求精确匹配权限码。
    /// 为什么 `*` 也要放行：契约规定超级管理员的权限数组就是 `["*"]`，
    ///   后端必须和前端保持一致的判定规则。
    pub fn has_permission(&self, code: &str) -> bool {
        self.permissions
            .iter()
            .any(|item| item == "*" || item == code)
    }

    /// 是否是超级管理员。
    pub fn is_admin(&self) -> bool {
        self.roles.iter().any(|role| role == "admin")
    }
}

/// 计算用户的权限码集合。
///
/// 做什么：
///   - 角色里有 `admin` → 返回 `["*"]`（全部权限）；
///   - 否则 → 收集该角色关联菜单的权限码并**去重**。
/// 为什么单独抽成纯函数：这条规则是整个权限体系的核心，必须能被单元测试直接验证，
///   不需要连数据库。
pub fn compute_permissions(role_codes: &[String], menu_permissions: &[String]) -> Vec<String> {
    if role_codes.iter().any(|code| code == "admin") {
        return vec!["*".to_string()];
    }
    let mut result: Vec<String> = Vec::new();
    for permission in menu_permissions {
        if permission.is_empty() {
            continue;
        }
        if !result.contains(permission) {
            result.push(permission.clone());
        }
    }
    result
}

/// 从请求头里取出 Bearer Token。
fn extract_bearer(parts: &Parts) -> Result<String, AppError> {
    let header = parts
        .headers
        .get(axum::http::header::AUTHORIZATION)
        .ok_or_else(|| AppError::Unauthorized("请先登录".to_string()))?;
    let value = header
        .to_str()
        .map_err(|_| AppError::Unauthorized("登录凭证格式错误".to_string()))?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))
        .unwrap_or(value)
        .trim();
    if token.is_empty() {
        return Err(AppError::Unauthorized("请先登录".to_string()));
    }
    Ok(token.to_string())
}

/// 认证一个请求：验签 → 查用户 → 查角色与权限。
///
/// 做什么：把「HTTP 请求」变成「CurrentUser」。
/// 为什么还要查库：Token 只能证明「签发时是这个人」，用户可能已被停用或删除，
///   所以必须确认账号仍然有效（`status = 1`）。
pub async fn authenticate(state: &AppState, parts: &Parts) -> Result<CurrentUser, AppError> {
    let token = extract_bearer(parts)?;
    let claims = decode_token(&state.config.jwt_secret, &token)?;

    let user_id: i64 = claims
        .sub
        .parse()
        .map_err(|_| AppError::Unauthorized("登录凭证无效，请重新登录".to_string()))?;

    let ds: &DataSource = state.registry.primary();
    let user = repository::user::find_user_by_id(ds, user_id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("用户不存在，请重新登录".to_string()))?;

    if user.status != 1 {
        return Err(AppError::Unauthorized(
            "账号已被停用，请联系管理员".to_string(),
        ));
    }

    let roles = repository::user::list_roles_of_user(ds, user_id).await?;
    let role_codes: Vec<String> = roles.iter().map(|r| r.role_code.clone()).collect();
    let menu_permissions = repository::user::list_permissions_of_user(ds, user_id).await?;
    let permissions = compute_permissions(&role_codes, &menu_permissions);

    Ok(CurrentUser {
        id: user.id,
        username: user.username,
        nickname: user.nickname,
        roles: role_codes,
        permissions,
    })
}

/// 提取器：当前登录用户。
///
/// 做什么：实现 `FromRequestParts` 后，处理器参数里写 `user: CurrentUser` 就能直接拿到登录人。
/// 为什么缓存到 `extensions`：同一次请求里如果既有 `CurrentUser` 又有 `RequirePerm`，
///   不应该查两次数据库；第一个提取器把结果放进 extensions，第二个直接复用。
impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(existing) = parts.extensions.get::<CurrentUser>() {
            return Ok(existing.clone());
        }
        let user = authenticate(state, parts).await?;
        parts.extensions.insert(user.clone());
        Ok(user)
    }
}

/// 提取器：要求某个权限码。
///
/// 做什么：先完成认证，再检查权限码；不满足直接返回 403。
/// 为什么权限不足是 403 而不是 401：401 的意思是「你没登录」，
///   而这里是「你登录了，但权限不够」——两种情况前端处理方式不同。
/// 为什么用泛型 `P` 携带权限码：提取器执行时拿不到处理器里写的字符串，
///   所以权限码必须写进**类型**里（见 `auth::permissions` 模块的解释）。
pub struct RequirePerm<P: PermissionCode>(PhantomData<P>);

impl<P: PermissionCode> FromRequestParts<AppState> for RequirePerm<P> {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = match parts.extensions.get::<CurrentUser>() {
            Some(existing) => existing.clone(),
            None => {
                let user = authenticate(state, parts).await?;
                parts.extensions.insert(user.clone());
                user
            }
        };

        if !user.has_permission(P::CODE) {
            return Err(AppError::Forbidden(format!(
                "没有操作权限（需要权限码：{}）",
                P::CODE
            )));
        }
        Ok(RequirePerm(PhantomData))
    }
}

/// 查询用户可见的菜单 id 集合（生成路由树时用）。
pub async fn allowed_menu_ids(
    ds: &DataSource,
    user: &CurrentUser,
) -> Result<HashSet<i64>, AppError> {
    if user.is_admin() {
        // 管理员拥有全部菜单（菜单可以在界面上新增，管理员应该立刻看到）。
        let menus = repository::menu::list_enabled_menus(ds).await?;
        return Ok(menus.into_iter().map(|m| m.id).collect());
    }
    let ids = repository::user::list_menu_ids_of_user(ds, user.id).await?;
    Ok(ids.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 管理员权限是星号() {
        let roles = vec!["admin".to_string()];
        let permissions = vec!["system:user:list".to_string()];
        assert_eq!(
            compute_permissions(&roles, &permissions),
            vec!["*".to_string()]
        );
    }

    #[test]
    fn 普通角色权限是菜单权限码去重() {
        let roles = vec!["operator".to_string()];
        let permissions = vec![
            "system:user:list".to_string(),
            "system:user:list".to_string(),
            "system:user:create".to_string(),
        ];
        assert_eq!(
            compute_permissions(&roles, &permissions),
            vec![
                "system:user:list".to_string(),
                "system:user:create".to_string()
            ]
        );
    }

    #[test]
    fn 权限判定规则() {
        let admin = CurrentUser {
            id: 1,
            username: "admin".into(),
            nickname: "管理员".into(),
            roles: vec!["admin".into()],
            permissions: vec!["*".into()],
        };
        assert!(admin.has_permission("system:user:delete"));
        assert!(admin.is_admin());

        let operator = CurrentUser {
            id: 2,
            username: "zhangsan".into(),
            nickname: "张三".into(),
            roles: vec!["operator".into()],
            permissions: vec!["system:user:list".into()],
        };
        assert!(operator.has_permission("system:user:list"));
        assert!(!operator.has_permission("system:user:delete"));
        assert!(!operator.is_admin());
    }
}
