//! 在架构中的位置：操作日志模块的请求/响应模型。
//! 初学者先看这里：操作日志写在 **analytics 数据源**（另一个 SQLite 文件），
//!   用来演示「同一个后端可以跨数据源读写」。
//! 用到的 API / 关键依赖：`serde`。

use serde::{Deserialize, Serialize};

use crate::models::common::{default_page, default_page_size, impl_paged};

/// 操作日志列表查询条件：`?page=1&pageSize=10&keyword=&success=`。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OperationLogQuery {
    /// 页码。
    #[serde(default = "default_page")]
    pub page: i64,
    /// 每页条数。
    #[serde(default = "default_page_size")]
    pub page_size: i64,
    /// 关键字：匹配操作人、模块或路径。
    #[serde(default)]
    pub keyword: Option<String>,
    /// 是否成功：1=成功 0=失败；不传表示不过滤。
    #[serde(default)]
    pub success: Option<i64>,
}

impl_paged!(OperationLogQuery);

/// 操作日志响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationLogDto {
    /// 主键 id。
    pub id: i64,
    /// 操作人账号。
    pub username: Option<String>,
    /// 模块，例如「用户管理」。
    pub module: Option<String>,
    /// 动作，例如「新增」。
    pub action: Option<String>,
    /// HTTP 方法。
    pub method: Option<String>,
    /// 请求路径。
    pub path: Option<String>,
    /// 来源 IP。
    pub ip: Option<String>,
    /// 请求参数摘要（JSON 字符串，已过滤敏感字段）。
    pub params: Option<String>,
    /// 是否成功：1=成功 0=失败。
    pub success: i64,
    /// 耗时（毫秒）。
    pub duration_ms: i64,
    /// 发生时间。
    pub created_at: Option<String>,
}
