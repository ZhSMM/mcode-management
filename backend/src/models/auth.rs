//! 在架构中的位置：认证模块的请求/响应模型（登录、当前用户信息）。
//! 初学者先看这里：`LoginResponse` 就是前端登录成功后拿到的全部信息：
//!   token（放在请求头里访问后续接口）、user（显示头像昵称）、roles（判断是不是管理员）、
//!   permissions（控制按钮显示）。前端登录后一般会把这四个都存进 Pinia。
//! 用到的 API / 关键依赖：`serde`（Serialize / Deserialize）。

use serde::{Deserialize, Serialize};

/// 登录请求体：`{"username": "admin", "password": "admin123456"}`。
#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    /// 登录账号。
    pub username: String,
    /// 明文密码，服务端会立刻用 Argon2id 校验，**永远不会**存明文。
    pub password: String,
}

/// 登录响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    /// JWT 令牌，后续请求放在 `Authorization: Bearer <token>` 请求头里。
    pub token: String,
    /// 令牌类型，固定 Bearer。
    pub token_type: String,
    /// 有效期（秒）。
    pub expires_in: i64,
    /// 当前登录用户的基本信息。
    pub user: UserBrief,
    /// 当前用户的角色码列表，例如 `["admin"]`。
    pub roles: Vec<String>,
    /// 当前用户的权限码列表；管理员是 `["*"]`，表示全部放行。
    pub permissions: Vec<String>,
}

/// 用户简要信息（登录响应与个人信息接口共用）。
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserBrief {
    /// 用户 id。
    pub id: i64,
    /// 登录账号。
    pub username: String,
    /// 昵称。
    pub nickname: String,
    /// 头像地址。
    pub avatar: String,
    /// 所属部门 id。
    pub dept_id: Option<i64>,
    /// 所属部门名称。
    pub dept_name: Option<String>,
}

/// 角色简要信息。
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RoleBrief {
    /// 角色 id。
    pub id: i64,
    /// 角色标识，例如 `admin`。
    pub role_code: String,
    /// 角色名称。
    pub role_name: String,
}

/// 当前登录用户信息响应体（`GET /api/auth/profile`）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileResponse {
    /// 当前用户信息。
    pub user: UserBrief,
    /// 角色码列表。
    pub roles: Vec<String>,
    /// 权限码列表。
    pub permissions: Vec<String>,
}
