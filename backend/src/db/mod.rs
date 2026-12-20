//! 在架构中的位置：数据库模块入口。这里只做「重新导出」，让上层用 `crate::db::pool::X` 就能拿到东西。
//! 初学者先看这里：Rust 的模块是**文件即模块**，`mod.rs` 的作用是「把子模块挂到父模块下面」。
//!   `pub mod pool;` 表示 `src/db/pool.rs` 里的内容可以通过 `crate::db::pool::...` 访问。
//! 用到的 API / 关键依赖：本项目内部模块；对外依赖 `sqlx`。

pub mod migrate;
pub mod pool;

pub use migrate::{run_migrations, MigrationReport};
pub use pool::{
    build_registry, create_pool, last_inserted_id, rewrite_placeholders, DataSource,
    DataSourceConfig, DataSourceRegistry, DbKind,
};
