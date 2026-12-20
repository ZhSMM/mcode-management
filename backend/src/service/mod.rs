//! 在架构中的位置：业务逻辑层（Service）。介于「路由层」与「数据访问层」之间。
//! 初学者先看这里：分层的意义是——路由层只管「解析请求 / 组装响应」，
//!   服务层只管「业务规则」（校验、组装、跨表查询），数据访问层只管「SQL」。
//!   这样想改业务规则时不用碰 HTTP 细节，想优化 SQL 时不用碰业务判断。
//! 用到的 API / 关键依赖：本项目内部模块（repository / models / auth）。

pub mod auth;
pub mod config;
pub mod dashboard;
pub mod dept;
pub mod dict;
pub mod menu;
pub mod role;
pub mod screen;
pub mod user;
