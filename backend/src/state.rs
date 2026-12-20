//! 在架构中的位置：应用状态（AppState）——所有处理器共享的「全局上下文」。
//! 初学者先看这里：Rust 没有「全局变量」，所以把需要共享的东西（配置 + 数据库注册表）
//!   打包成一个结构体，通过 Axum 的 `State` 提取器注入到每个处理器。
//!   `AppState` 必须实现 `Clone`（用 `Arc` 包一层，克隆时不会真的复制连接池）。
//! 用到的 API / 关键依赖：`std::sync::Arc`、`axum::extract::State`。

use std::sync::Arc;

use crate::config::AppConfig;
use crate::db::pool::{DataSource, DataSourceRegistry};

/// 全局应用状态。
#[derive(Clone, Debug)]
pub struct AppState {
    /// 应用配置。
    pub config: Arc<AppConfig>,
    /// 数据源注册表。
    pub registry: Arc<DataSourceRegistry>,
}

impl AppState {
    /// 创建应用状态。
    pub fn new(config: AppConfig, registry: DataSourceRegistry) -> Self {
        Self {
            config: Arc::new(config),
            registry: Arc::new(registry),
        }
    }

    /// 默认数据源（业务库）。
    pub fn primary(&self) -> &DataSource {
        self.registry.primary()
    }
}
