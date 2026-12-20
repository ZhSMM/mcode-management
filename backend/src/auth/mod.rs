//! 在架构中的位置：认证模块入口（JWT 签发/解析、密码哈希、请求守卫、权限码）。
//! 初学者先看这里：本模块回答两个问题——
//!   1)「你是谁？」→ `auth::jwt` 用 JWT 证明身份；`auth::password` 用 Argon2id 校验密码；
//!   2)「你能干什么？」→ `auth::guard` 从数据库算出当前用户的**权限码集合**，
//!      请求处理器用它做服务端校验（权限不足返回 403）。
//! 用到的 API / 关键依赖：`jsonwebtoken`、`argon2`、`axum::extract::FromRequestParts`。

pub mod guard;
pub mod jwt;
pub mod password;
pub mod permissions;

pub use guard::{authenticate, compute_permissions, CurrentUser, RequirePerm};
pub use jwt::{decode_token, issue_token, Claims, ISSUER};
pub use password::{hash_password, verify_password};
pub use permissions::*;
