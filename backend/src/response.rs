//! 在架构中的位置：统一响应包装层。所有对外 JSON 都从这里出去，前端 axios 拦截器才能稳定解包。
//! 初学者先看这里：`ApiResponse` 就是契约里的 `{ code, message, data }`；`ApiJson` / `ApiQuery` /
//!   `ApiPath` 是三个「统一入参解析」的提取器，把解析失败也变成同样的 JSON 错误格式，
//!   避免有的接口返回 JSON、有的返回纯文本，害得前端要写两套判断。
//! 用到的 API / 关键依赖：`axum::Json`、`axum::extract::{FromRequest, FromRequestParts}`、
//!   `serde`、`serde_json`。
//!
//! 契约对应：CONTRACT.md 第 6 节「统一响应格式」「分页数据统一结构」。

use std::sync::Arc;

use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request};
use axum::http::request::Parts;
use axum::Json;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

use crate::error::AppError;

/// 统一响应体：`{ "code": 0, "message": "ok", "data": ... }`。
///
/// 为什么 code 与 HTTP 状态码同时存在：HTTP 状态码给浏览器/网关看，业务 code 给前端 JS 看，
/// 两者同时正确才能既满足监控又满足前端逻辑。
#[derive(Debug, Clone, Serialize)]
pub struct ApiResponse<T> {
    /// 0 表示成功；其余取值与 HTTP 状态码一致（400/401/403/404/500）。
    pub code: i32,
    /// 人类可读的中文提示，前端可直接 `ElMessage.error(message)` 展示。
    pub message: String,
    /// 真正的业务数据。
    pub data: T,
}

impl<T> ApiResponse<T> {
    /// 构造一个成功响应。
    pub fn ok(data: T) -> Self {
        Self {
            code: 0,
            message: "ok".to_string(),
            data,
        }
    }

    /// 构造一个带自定义提示的成功响应（例如「新增成功」）。
    pub fn ok_with_message(data: T, message: impl Into<String>) -> Self {
        Self {
            code: 0,
            message: message.into(),
            data,
        }
    }
}

/// 分页结果结构：`{ list, total, page, pageSize }`。
///
/// 为什么字段名是 camelCase：前端是 TypeScript + Element Plus，契约里也写死了 camelCase，
/// 所以这里用 `rename_all = "camelCase"` 一次性把 `page_size` 转成 `pageSize`。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageResult<T> {
    /// 当前页数据。
    pub list: Vec<T>,
    /// 总条数（用于前端分页器）。
    pub total: i64,
    /// 当前页码，从 1 开始。
    pub page: i64,
    /// 每页条数。
    pub page_size: i64,
}

impl<T> PageResult<T> {
    /// 用列表与查询条件拼装分页结果。
    pub fn new(list: Vec<T>, total: i64, page: i64, page_size: i64) -> Self {
        Self {
            list,
            total,
            page,
            page_size,
        }
    }
}

/// 统一 JSON 请求体提取器。
///
/// 做什么：把 `axum::Json` 的解析失败（前端传来的不是合法 JSON、字段类型不对）转成
///   400 + 统一 JSON 错误体，而不是 axum 默认的纯文本。
/// 为什么这样做：契约要求**所有**接口的响应格式一致，否则前端拦截器要兼容两种格式。
pub struct ApiJson<T>(pub T);

impl<T, S> FromRequest<S> for ApiJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(ApiJson(value)),
            Err(rejection) => Err(AppError::BadRequest(format!(
                "请求参数格式错误：{}",
                rejection.body_text()
            ))),
        }
    }
}

/// 统一查询串提取器（`?page=1&pageSize=10`）。
///
/// 做什么：把 `axum::Query` 的解析失败（例如 `page=abc`）转成 400 + 统一 JSON 错误体。
pub struct ApiQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiQuery<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(ApiQuery(value)),
            Err(rejection) => Err(AppError::BadRequest(format!(
                "查询参数格式错误：{}",
                rejection.body_text()
            ))),
        }
    }
}

/// 统一路径参数提取器（`/api/users/{id}`）。
///
/// 做什么：把 `axum::Path` 的解析失败（例如 `/api/users/abc`）转成 400 + 统一 JSON 错误体。
pub struct ApiPath<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiPath<T>
where
    T: DeserializeOwned + Send + 'static,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(ApiPath(value)),
            Err(rejection) => Err(AppError::BadRequest(format!(
                "路径参数格式错误：{}",
                rejection.body_text()
            ))),
        }
    }
}

/// 常用 JSON 值别名，方便在响应体里放任意结构（例如操作日志的参数摘要）。
pub type JsonValue = Arc<Value>;
