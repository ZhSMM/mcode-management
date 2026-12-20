//! 在架构中的位置：用户模块的请求/响应模型。
//! 初学者先看这里：注意「响应对象里没有 password_hash」——密码哈希是后端内部数据，
//!   永远不序列化给前端，这是安全底线。
//! 用到的 API / 关键依赖：`serde`、`axum::extract::Query`。

use serde::{Deserialize, Serialize};

use crate::models::auth::RoleBrief;
use crate::models::common::{default_page, default_page_size, impl_paged};

/// 用户列表查询条件：`?page=1&pageSize=10&keyword=&status=&deptId=`。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserQuery {
    /// 页码。
    #[serde(default = "default_page")]
    pub page: i64,
    /// 每页条数。
    #[serde(default = "default_page_size")]
    pub page_size: i64,
    /// 关键字：匹配用户名或昵称。
    #[serde(default)]
    pub keyword: Option<String>,
    /// 状态过滤：1=启用 0=停用；不传表示不过滤。
    #[serde(default)]
    pub status: Option<i64>,
    /// 部门过滤。
    #[serde(default)]
    pub dept_id: Option<i64>,
}

impl_paged!(UserQuery);

/// 用户详情响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    /// 用户 id。
    pub id: i64,
    /// 登录账号。
    pub username: String,
    /// 昵称。
    pub nickname: String,
    /// 邮箱。
    pub email: String,
    /// 手机号。
    pub phone: String,
    /// 头像地址。
    pub avatar: String,
    /// 所属部门 id。
    pub dept_id: Option<i64>,
    /// 所属部门名称（联表查出来，方便前端直接显示）。
    pub dept_name: Option<String>,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 最后登录时间。
    pub last_login_at: Option<String>,
    /// 创建时间。
    pub created_at: Option<String>,
    /// 已分配的角色。
    pub roles: Vec<RoleBrief>,
}

/// 新增用户请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    /// 登录账号（必填且唯一）。
    pub username: String,
    /// 初始密码；不传则使用参数配置里的默认密码。
    #[serde(default)]
    pub password: Option<String>,
    /// 昵称。
    #[serde(default)]
    pub nickname: Option<String>,
    /// 邮箱。
    #[serde(default)]
    pub email: Option<String>,
    /// 手机号。
    #[serde(default)]
    pub phone: Option<String>,
    /// 头像地址。
    #[serde(default)]
    pub avatar: Option<String>,
    /// 所属部门 id。
    #[serde(default)]
    pub dept_id: Option<i64>,
    /// 状态：1=启用 0=停用。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
    /// 要分配的角色 id 列表。
    #[serde(default)]
    pub role_ids: Option<Vec<i64>>,
}

/// 修改用户请求体（不含密码）。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserRequest {
    /// 昵称。
    #[serde(default)]
    pub nickname: Option<String>,
    /// 邮箱。
    #[serde(default)]
    pub email: Option<String>,
    /// 手机号。
    #[serde(default)]
    pub phone: Option<String>,
    /// 头像地址。
    #[serde(default)]
    pub avatar: Option<String>,
    /// 所属部门 id。
    #[serde(default)]
    pub dept_id: Option<i64>,
    /// 状态：1=启用 0=停用。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}

/// 重置密码请求体。
#[derive(Debug, Clone, Deserialize)]
pub struct ResetPasswordRequest {
    /// 新密码（明文，服务端会做 Argon2id 哈希后存库）。
    pub password: String,
}

/// 分配角色请求体。
///
/// 为什么要写 `rename_all = "camelCase"`：
///   前端发过来的是 `{ "roleIds": [1, 2] }`，如果这里还用 snake_case 的 `role_ids`，
///   serde 反序列化会直接失败（400），「分配角色」功能就完全用不了。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignRolesRequest {
    /// 角色 id 列表（整体覆盖，不是追加）。
    pub role_ids: Vec<i64>,
}
