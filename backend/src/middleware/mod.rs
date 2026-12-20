//! 在架构中的位置：中间件层（横切关注点）。
//! 初学者先看这里：中间件是「每个请求都会经过」的一层代码，适合放
//!   跨接口的通用逻辑：CORS 跨域、请求日志、操作日志。
//!   Axum 的中间件用 `axum::middleware::from_fn`（或 `from_fn_with_state`）注册，
//!   注册顺序是「后加的在外层」。
//! 用到的 API / 关键依赖：`tower_http::cors`、`axum::middleware::Next`、`axum::extract::Request`。

pub mod cors;
pub mod operation_log;
pub mod request_log;
