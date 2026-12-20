//! 在架构中的位置：数据模型层（DTO）。定义「请求体」「响应体」「查询条件」的结构体。
//! 初学者先看这里：Rust 的结构体 + serde 就是接口契约。
//!   - `#[derive(Deserialize)]` 表示「前端可以传进来」；
//!   - `#[derive(Serialize)]` 表示「可以返回给前端」；
//!   - `#[serde(rename_all = "camelCase")]` 表示 JSON 字段用小驼峰（前端是 TypeScript，写成 snake_case 会不匹配）。
//! 用到的 API / 关键依赖：`serde`、`axum::extract::Query` 用的 `serde::Deserialize`。
//!
//! 契约对应：CONTRACT.md 第 7 节各接口的请求/响应结构。

pub mod auth;
pub mod common;
pub mod config;
pub mod dashboard;
pub mod dept;
pub mod dict;
pub mod menu;
pub mod operation_log;
pub mod role;
pub mod screen;
pub mod user;
