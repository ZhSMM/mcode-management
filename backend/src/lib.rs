//! 在架构中的位置：**库入口**。把整个后端组织成一个 Rust 库，好处有两个：
//!   1) `main.rs` 只负责「读配置 → 建池 → 跑迁移 → 监听端口」；
//!   2) 集成测试（`tests/api_test.rs`）可以直接 `use management_backend::...`，
//!      在进程内构造整个服务并发起请求，不需要真的启动一个进程。
//! 初学者先看这里：先读 `bootstrap()`——它是整个服务的「启动三步曲」，
//!   再读 `routes::router()`——它是「URL → 处理函数」的总表。
//! 用到的 API / 关键依赖：`axum::Router`、`sqlx`、`tokio`。

pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod middleware;
pub mod models;
pub mod repository;
pub mod response;
pub mod routes;
pub mod service;
pub mod state;

use axum::Router;

use crate::config::AppConfig;
use crate::db::pool::{DataSourceConfig, DataSourceRegistry};
use crate::error::AppError;
use crate::state::AppState;

/// 启动引导：建立数据源连接池 → 执行数据库迁移 → 返回应用状态。
///
/// 做什么：
///   1) 安装 SQLx 的 Any 驱动（必须在建连接之前）；
///   2) 按配置创建每个数据源的连接池；
///   3) 对每个开启了 `run_migrations` 的数据源执行 Flyway 风格迁移。
/// 为什么迁移必须在监听端口之前完成：契约第 5 节明确要求「迁移在应用开始监听端口之前完成，
///   失败则不启动服务」。否则会出现「服务已经对外提供接口，但表还没建好」的窗口期。
pub async fn bootstrap(
    config: AppConfig,
    datasources: Vec<DataSourceConfig>,
    default_datasource: String,
) -> Result<AppState, AppError> {
    // 统一驱动（sqlite / mysql / postgres）只注册一次，内部用 Once 保证幂等。
    sqlx::any::install_default_drivers();

    let registry: DataSourceRegistry =
        db::pool::build_registry(&default_datasource, datasources, &config::migrations_root())
            .await?;

    for name in registry.names() {
        let Some(ds) = registry.get(&name) else {
            continue;
        };
        if !ds.run_migrations {
            tracing::info!(datasource = %name, "该数据源未开启自动迁移，跳过");
            continue;
        }
        let report = db::migrate::run_migrations(ds).await?;
        tracing::info!(
            datasource = %name,
            applied = report.applied.len(),
            skipped = report.skipped.len(),
            "迁移完成"
        );
    }

    Ok(AppState::new(config, registry))
}

/// 组装可运行的 Router（路由 + 中间件 + 状态）。
///
/// 做什么：把 `routes::router` 包一层，方便 main 与集成测试共用同一份组装逻辑。
pub fn build_app(state: AppState) -> Router {
    routes::router(state)
}
