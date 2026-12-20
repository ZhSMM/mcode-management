//! 在架构中的位置：角色模块的请求/响应模型。
//! 初学者先看这里：角色 = 一组权限的集合。`role_code` 是给程序看的标识（如 `admin`），
//!   `role_name` 是给人看的名字（如「超级管理员」）。前端 `v-role` 指令比较的是 `role_code`。
//! 用到的 API / 关键依赖：`serde`。

use serde::{Deserialize, Serialize};

use crate::models::common::{default_page, default_page_size, impl_paged};

/// 角色列表查询条件。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RoleQuery {
    /// 页码。
    #[serde(default = "default_page")]
    pub page: i64,
    /// 每页条数。
    #[serde(default = "default_page_size")]
    pub page_size: i64,
    /// 关键字：匹配角色标识或角色名称。
    #[serde(default)]
    pub keyword: Option<String>,
    /// 状态过滤。
    #[serde(default)]
    pub status: Option<i64>,
}

impl_paged!(RoleQuery);

/// 角色详情响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleDto {
    /// 角色 id。
    pub id: i64,
    /// 角色标识，例如 `admin`。
    pub role_code: String,
    /// 角色名称。
    pub role_name: String,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 该角色下的用户数量（角色列表页要显示）。
    pub user_count: i64,
    /// 创建时间。
    pub created_at: Option<String>,
}

/// 新增角色请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoleRequest {
    /// 角色标识（必填且唯一）。
    pub role_code: String,
    /// 角色名称（必填）。
    pub role_name: String,
    /// 状态：1=启用 0=停用。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}

/// 修改角色请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoleRequest {
    /// 角色名称。
    #[serde(default)]
    pub role_name: Option<String>,
    /// 状态。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}

/// 角色已分配的菜单 id 响应体。
///
/// 为什么要写 `rename_all = "camelCase"`：
///   Rust 字段名按规范用 snake_case（`menu_ids`），但前端是 TypeScript，
///   契约里约定的是 camelCase（`menuIds`）。少了这一行，
///   前端 `assigned?.menuIds` 会拿到 `undefined`，角色分配弹窗里勾选状态全部丢失。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleMenusResponse {
    /// 菜单 id 列表（前端勾选树用）。
    pub menu_ids: Vec<i64>,
}

/// 分配菜单/权限请求体。
///
/// 同上：前端发过来的是 `{ "menuIds": [...] }`，必须用 camelCase 接收。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignMenusRequest {
    /// 菜单 id 列表（整体覆盖）。
    pub menu_ids: Vec<i64>,
}
