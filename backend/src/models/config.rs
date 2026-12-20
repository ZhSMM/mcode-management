//! 在架构中的位置：参数配置模块的请求/响应模型。
//! 初学者先看这里：参数配置 = 键值对形式的运行时配置（例如「首页标题」「上传大小限制」），
//!   改数据库里的值就能改变程序行为，不用重新发版。
//! 用到的 API / 关键依赖：`serde`。

use serde::{Deserialize, Serialize};

use crate::models::common::{default_page, default_page_size, impl_paged};

/// 参数列表查询条件。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConfigQuery {
    /// 页码。
    #[serde(default = "default_page")]
    pub page: i64,
    /// 每页条数。
    #[serde(default = "default_page_size")]
    pub page_size: i64,
    /// 关键字：匹配参数名或参数键。
    #[serde(default)]
    pub keyword: Option<String>,
}

impl_paged!(ConfigQuery);

/// 参数配置响应体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigDto {
    /// 主键 id。
    pub id: i64,
    /// 参数名（键），例如 `sys.index.title`。
    pub config_key: String,
    /// 参数值。
    pub config_value: Option<String>,
    /// 参数显示名。
    pub config_name: Option<String>,
    /// 备注。
    pub remark: String,
    /// 创建时间。
    pub created_at: Option<String>,
}

/// 新增参数请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateConfigRequest {
    /// 参数名（唯一）。
    pub config_key: String,
    /// 参数值。
    #[serde(default)]
    pub config_value: Option<String>,
    /// 参数显示名。
    #[serde(default)]
    pub config_name: Option<String>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}

/// 修改参数请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConfigRequest {
    /// 参数值。
    #[serde(default)]
    pub config_value: Option<String>,
    /// 参数显示名。
    #[serde(default)]
    pub config_name: Option<String>,
    /// 备注。
    #[serde(default)]
    pub remark: Option<String>,
}
