//! 在架构中的位置：全局错误类型层。HTTP 处理器里任何 `?` 失败都会冒泡到这里，由 `IntoResponse`
//!   统一翻译成「HTTP 状态码 + 契约规定的 JSON 响应体」。
//! 初学者先看这里：`AppError` 是本项目**唯一**的错误出口。请不要在处理器里手写 `Json(...)` 返回错误，
//!   直接 `return Err(AppError::NotFound("用户不存在".into()))?` 即可，状态码与响应体由本文件统一保证。
//! 用到的 API / 关键依赖：`axum::response::IntoResponse`、`axum::http::StatusCode`、`thiserror`。
//!
//! 契约对应：CONTRACT.md 第 6 节「统一响应格式 / 错误码约定」。
//!   code=400 参数校验失败或业务规则不满足；401 未登录或 Token 无效；403 已登录但权限不足；
//!   404 资源不存在；500 服务器内部错误。

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::Value;

use crate::response::ApiResponse;

/// 全局错误类型。
///
/// 为什么用枚举而不是字符串：枚举能让编译器保证「每一种错误都有确定的 HTTP 状态码」，
/// 不会出现某个分支忘记设置状态码而全部变成 200 的情况。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// 400：参数不合法 / 业务规则不满足（例如用户名重复、删除有子节点的菜单）。
    #[error("{0}")]
    BadRequest(String),
    /// 401：未登录、Token 缺失、Token 过期或签名不对。
    #[error("{0}")]
    Unauthorized(String),
    /// 403：已经登录，但当前用户没有该接口要求的权限码。
    #[error("{0}")]
    Forbidden(String),
    /// 404：资源不存在。
    #[error("{0}")]
    NotFound(String),
    /// 500：服务器内部错误（数据库异常、序列化失败等）。对外只返回笼统提示，细节写日志。
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    /// 返回该错误对应的 HTTP 状态码。
    ///
    /// 为什么单独抽一个函数：`IntoResponse` 里需要同时用到状态码和 body，用一个函数避免两处映射写错。
    pub fn status(&self) -> StatusCode {
        match self {
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            AppError::Forbidden(_) => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// 返回该错误对应的业务错误码（与 HTTP 状态码数值一致，方便前端只判断一个数字）。
    pub fn code(&self) -> i32 {
        self.status().as_u16() as i32
    }

    /// 返回给前端展示的中文提示。
    ///
    /// 为什么 500 要隐藏细节：数据库错误里可能包含表名、SQL 片段甚至文件路径，
    /// 直接暴露给前端属于信息泄露；真实原因写进服务端日志即可。
    pub fn public_message(&self) -> String {
        match self {
            AppError::BadRequest(m)
            | AppError::Unauthorized(m)
            | AppError::Forbidden(m)
            | AppError::NotFound(m) => m.clone(),
            AppError::Internal(_) => "服务器内部错误，请稍后重试".to_string(),
        }
    }
}

/// 把 `AppError` 转换成 HTTP 响应。
///
/// 为什么 `IntoResponse`：`?` 运算符在处理器里遇到 `Err(AppError)` 时，
/// 会调用这个转换函数生成最终响应，这样错误格式永远不会走样。
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        let code = self.code();
        let message = self.public_message();

        // 500 级别的错误在服务端留下完整原因，方便排查。
        if status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!(error = %self, "服务器内部错误");
        } else {
            tracing::warn!(code, message = %message, "请求被拒绝");
        }

        let body = ApiResponse {
            code,
            message,
            data: Value::Null,
        };
        (status, Json(body)).into_response()
    }
}

/// SQLx 错误统一转成 500。
///
/// 为什么统一转 500：SQL 出错通常是「服务端写错了 SQL」而不是「用户传错了参数」，
/// 所以不应该把 sqlx 的原始报错直接抛给前端。
impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        AppError::Internal(format!("数据库操作失败: {err}"))
    }
}

/// IO 错误（读写迁移脚本、配置文件）统一转成 500。
impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::Internal(format!("文件读写失败: {err}"))
    }
}

/// JSON 解析错误（配置 TOML 转 JSON 等）统一转成 500。
impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::Internal(format!("JSON 处理失败: {err}"))
    }
}

/// 通用便捷构造：把任意 `Display` 错误包成 500。
impl From<anyhow_lite::Error> for AppError {
    fn from(err: anyhow_lite::Error) -> Self {
        AppError::Internal(err.to_string())
    }
}

/// 占位用的轻量错误包装，避免额外引入 anyhow 依赖。
///
/// 为什么要有它：迁移器里 `Box<dyn std::error::Error>` 与 `AppError` 之间需要一个转换桥梁，
/// 这里用字符串包装即可满足需求，不引入新的第三方依赖。
pub mod anyhow_lite {
    use std::fmt;

    /// 一个只包装字符串的轻量错误类型。
    #[derive(Debug)]
    pub struct Error(pub String);

    impl fmt::Display for Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    impl std::error::Error for Error {}

    impl From<String> for Error {
        fn from(value: String) -> Self {
            Error(value)
        }
    }

    impl From<&str> for Error {
        fn from(value: &str) -> Self {
            Error(value.to_string())
        }
    }
}
