//! 在架构中的位置：部门模块的请求/响应模型。
//! 初学者先看这里：部门是一棵树（`parent_id = 0` 是根部门），用户挂在部门下面。
//!   前端「用户管理」页新增/编辑用户时要选部门，就是靠这个接口拿到列表后自己拼成树。
//! 用到的 API / 关键依赖：`serde`。
//!
//! 契约对应：CONTRACT.md 第 7 节「部门列表」接口。

use serde::Serialize;

/// 部门 DTO（返回给前端）。
///
/// 注意 `rename_all = "camelCase"`：`parent_id` / `dept_name` 在 Rust 里是 snake_case，
///   但前端 TypeScript 约定用 camelCase（`parentId` / `deptName`），少了这一行就对不上。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeptDto {
    /// 部门 id。
    pub id: i64,
    /// 父部门 id，0 表示根部门。
    pub parent_id: i64,
    /// 部门名称。
    pub dept_name: String,
    /// 部门编码。
    pub dept_code: Option<String>,
    /// 排序号。
    pub sort_order: i64,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 创建时间。
    pub created_at: Option<String>,
}
