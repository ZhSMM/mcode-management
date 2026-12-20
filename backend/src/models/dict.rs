//! 在架构中的位置：字典模块的请求/响应模型。
//! 初学者先看这里：字典 = 「枚举值的统一管理」。例如用户状态有「正常 / 停用」，
//!   前端下拉框不该硬编码这些值，而是调 `GET /api/dicts/sys_user_status/items` 拿。
//! 用到的 API / 关键依赖：`serde`。

use serde::{Deserialize, Serialize};

use crate::models::common::{default_page, default_page_size, impl_paged};

/// 字典类型列表查询条件。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DictTypeQuery {
    /// 页码。
    #[serde(default = "default_page")]
    pub page: i64,
    /// 每页条数。
    #[serde(default = "default_page_size")]
    pub page_size: i64,
    /// 关键字：匹配字典名称或类型编码。
    #[serde(default)]
    pub keyword: Option<String>,
    /// 状态过滤。
    #[serde(default)]
    pub status: Option<i64>,
}

impl_paged!(DictTypeQuery);

/// 字典项列表查询条件。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DictItemQuery {
    /// 页码。
    #[serde(default = "default_page")]
    pub page: i64,
    /// 每页条数。
    #[serde(default = "default_page_size")]
    pub page_size: i64,
    /// 所属字典类型。
    #[serde(default)]
    pub dict_type: Option<String>,
    /// 关键字：匹配显示文本或存储值。
    #[serde(default)]
    pub keyword: Option<String>,
    /// 状态过滤。
    #[serde(default)]
    pub status: Option<i64>,
}

impl_paged!(DictItemQuery);

/// 字典类型响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictTypeDto {
    /// 主键 id。
    pub id: i64,
    /// 字典名称，例如「用户状态」。
    pub dict_name: String,
    /// 字典类型编码，例如 `sys_user_status`。
    pub dict_type: String,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 创建时间。
    pub created_at: Option<String>,
}

/// 字典项响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictItemDto {
    /// 主键 id。
    pub id: i64,
    /// 所属字典类型编码。
    pub dict_type: String,
    /// 显示文本。
    pub label: String,
    /// 存储值。
    pub value: String,
    /// 排序号。
    pub sort_order: i64,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 创建时间。
    pub created_at: Option<String>,
}

/// 新增字典类型请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDictTypeRequest {
    /// 字典名称。
    pub dict_name: String,
    /// 字典类型编码（唯一）。
    pub dict_type: String,
    /// 状态。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}

/// 修改字典类型请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDictTypeRequest {
    /// 字典名称。
    #[serde(default)]
    pub dict_name: Option<String>,
    /// 状态。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}

/// 新增字典项请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDictItemRequest {
    /// 所属字典类型编码。
    pub dict_type: String,
    /// 显示文本。
    pub label: String,
    /// 存储值。
    pub value: String,
    /// 排序号。
    #[serde(default)]
    pub sort_order: Option<i64>,
    /// 状态。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}

/// 修改字典项请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDictItemRequest {
    /// 显示文本。
    #[serde(default)]
    pub label: Option<String>,
    /// 存储值。
    #[serde(default)]
    pub value: Option<String>,
    /// 排序号。
    #[serde(default)]
    pub sort_order: Option<i64>,
    /// 状态。
    #[serde(default)]
    pub status: Option<i64>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}
