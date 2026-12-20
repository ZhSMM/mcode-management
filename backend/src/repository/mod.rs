//! 在架构中的位置：数据访问层（Repository）。这里是**唯一**写 SQL 的地方。
//! 初学者先看这里：本项目**只使用 SQLx 的运行时查询**（`sqlx::query` + `Row::try_get`），
//!   不使用 `sqlx::query!` 宏。原因是宏需要在**编译期**连上数据库并校验 SQL，
//!   一旦数据库没启动，`cargo build` 就会失败——对初学者极不友好。
//!   运行时查询的代价是少了编译期类型检查，收益是「改一行 SQL 不用重编译数据库」。
//!   为了弥补类型安全，这里统一手动 `row.try_get::<i64, _>("id")` 映射到自有结构体，
//!   不使用 `#[derive(sqlx::FromRow)]`（跨引擎泛型容易编译失败）。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`、`sqlx::Transaction`。

pub mod config;
pub mod dept;
pub mod dict;
pub mod menu;
pub mod operation_log;
pub mod role;
pub mod screen;
pub mod user;
