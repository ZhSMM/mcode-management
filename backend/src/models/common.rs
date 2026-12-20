//! 在架构中的位置：模型层的公共零件（分页参数、时间工具）。
//! 初学者先看这里：分页接口几乎长得都一样（page / pageSize / offset / limit），
//!   所以用「宏」一次性给各个查询结构体生成 `offset()` 与 `limit()` 方法，避免复制粘贴。
//! 用到的 API / 关键依赖：`serde::Deserialize`、`chrono`。

use serde::Deserialize;

/// 分页查询的公共字段。
///
/// 为什么 `page_size` 要限制上限：前端如果传 `pageSize=1000000`，
///   数据库会一次性把整表读出来，既拖慢服务又可能把内存打满。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageQuery {
    /// 页码，从 1 开始。
    #[serde(default = "default_page")]
    pub page: i64,
    /// 每页条数。
    #[serde(default = "default_page_size")]
    pub page_size: i64,
}

/// 默认页码。
pub fn default_page() -> i64 {
    1
}

/// 默认每页条数。
pub fn default_page_size() -> i64 {
    10
}

/// 给带 `page` / `page_size` 字段的查询结构体生成 `offset()` 与 `limit()`。
///
/// 做什么：把页码换算成 SQL 需要的 `OFFSET` 与 `LIMIT`。
/// 为什么用宏：这些方法体完全一样，用宏生成比复制 5 遍更不容易写错。
macro_rules! impl_paged {
    ($ty:ty) => {
        impl $ty {
            /// SQL 的 OFFSET 值（第几页就跳过多少条）。
            pub fn offset(&self) -> i64 {
                (self.page.max(1) - 1) * self.page_size.max(1)
            }

            /// SQL 的 LIMIT 值，并强制限制在 1..=200 之间。
            pub fn limit(&self) -> i64 {
                self.page_size.clamp(1, 200)
            }
        }
    };
}

pub(crate) use impl_paged;

/// 生成「当前时间字符串」，格式 `YYYY-MM-DD HH:MM:SS`。
///
/// 为什么统一用 TEXT 存时间：契约要求三种数据库都用同样的文本格式，
///   这样跨引擎读取时不需要做类型转换，代码只有一套。
pub fn now_string() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 生成 SQL `LIKE` 用的模糊匹配串：`%关键词%`。
///
/// 为什么在 Rust 里拼而不是在 SQL 里拼：MySQL 的 `CONCAT` 与 SQLite 的 `||` 语法不同，
///   在 Rust 里拼好再传参，三种数据库通用。
pub fn like_pattern(keyword: &str) -> String {
    format!("%{keyword}%")
}
