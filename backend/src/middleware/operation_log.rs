//! 在架构中的位置：操作日志中间件——把每次接口调用记录到 **analytics 数据源** 的 `operation_log` 表。
//! 初学者先看这里：这是本项目演示「跨数据源」的地方：
//!   业务数据在 primary，操作日志在 analytics，两者独立建库、独立迁移。
//!   安全重点：写日志前**必须过滤敏感字段**（password / token / authorization），
//!   否则日志表会把用户密码明文存下来，等于开了个后门。
//! 用到的 API / 关键依赖：`axum::middleware::Next`、`axum::body::to_bytes`、
//!   `serde_json`（构造参数摘要）、`jsonwebtoken`（从 Token 里取操作人）。
//!
//! 契约对应：CONTRACT.md 第 4.10 节（operation_log 表）、第 12 节联调第 3 条。

use std::time::Instant;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;

use crate::auth::jwt::decode_token;
use crate::repository;
use crate::state::AppState;

/// 允许记录的最大请求体大小（字节）。超过就只记摘要，不记内容。
const MAX_BODY_SIZE: usize = 64 * 1024;

/// 需要过滤的敏感字段关键字（不区分大小写）。
const SENSITIVE_KEYS: [&str; 8] = [
    "password",
    "passwd",
    "pwd",
    "token",
    "authorization",
    "secret",
    "access_token",
    "refresh_token",
];

/// 操作日志中间件。
///
/// 做什么：
///   1) 记录方法、路径、IP、耗时、状态码；
///   2) 把 query 与 JSON 请求体整理成参数摘要（过滤敏感字段）；
///   3) 请求结束后写入 analytics 数据源。
/// 为什么要在中间件里做：这样**所有**接口都会自动留痕，开发者不用在每个处理器里手写。
pub async fn operation_log(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().as_str().to_string();
    let uri = request.uri().clone();
    let path = uri.path().to_string();
    let query = uri.query().unwrap_or_default().to_string();
    let ip = client_ip(&request);

    // 先把 Authorization 头取出来（后面 body 会被消费掉）。
    let token = request
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());

    // 读取请求体并放回去：中间件读过的 body 必须重新塞回请求，下游处理器才能正常解析。
    let (parts, body) = request.into_parts();
    let bytes = axum::body::to_bytes(body, MAX_BODY_SIZE)
        .await
        .unwrap_or_default();
    let body_text = String::from_utf8_lossy(&bytes).to_string();
    let request = Request::from_parts(parts, Body::from(bytes));

    let started = Instant::now();
    let response = next.run(request).await;
    let duration_ms = started.elapsed().as_millis() as i64;
    let status = response.status();

    // 健康检查不记日志，避免刷屏。
    if !path.starts_with("/api/health") {
        let username = token
            .as_deref()
            .and_then(|value| {
                value
                    .strip_prefix("Bearer ")
                    .or_else(|| value.strip_prefix("bearer "))
            })
            .and_then(|value| decode_token(&state.config.jwt_secret, value).ok())
            .map(|claims| claims.username)
            // 登录请求本身还没有 Token，但从请求体里能知道是谁在登录。
            .or_else(|| login_username(&body_text));

        let (module, action) = describe(&method, &path);
        let params = build_params(&query, &body_text);

        if let Some(analytics) = state.registry.get("analytics") {
            let result = repository::operation_log::insert_operation_log(
                analytics,
                username.as_deref(),
                Some(&module),
                Some(&action),
                Some(&method),
                Some(&path),
                Some(&ip),
                Some(&params),
                if status.is_success() { 1 } else { 0 },
                duration_ms,
            )
            .await;
            if let Err(e) = result {
                // 写日志失败不能影响业务响应，只在服务端记一条警告。
                tracing::warn!(error = %e, "写操作日志失败");
            }
        }
    }

    response
}

/// 取客户端 IP。
///
/// 做什么：优先读 `x-forwarded-for`（经过 Nginx 反向代理时用它），
///   否则用 `x-real-ip`，都没有就返回 `unknown`。
fn client_ip(request: &Request) -> String {
    request
        .headers()
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().to_string())
        .or_else(|| {
            request
                .headers()
                .get("x-real-ip")
                .and_then(|value| value.to_str().ok())
                .map(|value| value.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

/// 根据 HTTP 方法与路径推断「模块」和「动作」。
fn describe(method: &str, path: &str) -> (String, String) {
    let module = if path.contains("/users") {
        "用户管理"
    } else if path.contains("/roles") {
        "角色管理"
    } else if path.contains("/menus") {
        "菜单管理"
    } else if path.contains("/dict") {
        "字典管理"
    } else if path.contains("/configs") {
        "参数配置"
    } else if path.contains("/operation-logs") {
        "操作日志"
    } else if path.contains("/dashboard") {
        "仪表盘"
    } else if path.contains("/auth") {
        "认证"
    } else {
        "系统"
    }
    .to_string();

    let action = match method {
        "GET" => "查询",
        "POST" => "新增",
        "PUT" | "PATCH" => "修改",
        "DELETE" => "删除",
        _ => "操作",
    }
    .to_string();

    (module, action)
}

/// 从登录请求体里取出账号（用于给登录操作日志记录操作人）。
///
/// 做什么：解析 JSON 请求体，取出 `username` 字段。
/// 为什么需要：登录时用户还没拿到 Token，没法从 Token 里解析操作人。
fn login_username(body: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(body).ok()?;
    value
        .get("username")
        .and_then(|item| item.as_str())
        .map(|item| item.to_string())
}

/// 构造请求参数摘要（JSON 字符串）。
///
/// 做什么：把 query 参数与 JSON 请求体合并成一个 JSON 对象。
/// 为什么用 JSON 而不是直接存原始字符串：JSON 结构清晰，方便后台按字段检索。
fn build_params(query: &str, body: &str) -> String {
    let mut result = serde_json::Map::new();

    if !query.is_empty() {
        let mut query_map = serde_json::Map::new();
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let mut parts = pair.splitn(2, '=');
            let key = parts.next().unwrap_or_default();
            let value = parts.next().unwrap_or_default();
            query_map.insert(
                url_decode(key),
                serde_json::Value::String(url_decode(value)),
            );
        }
        result.insert(
            "query".to_string(),
            sanitize(serde_json::Value::Object(query_map)),
        );
    }

    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if value.is_object() || value.is_array() {
            result.insert("body".to_string(), sanitize(value));
        }
    }

    serde_json::Value::Object(result).to_string()
}

/// 递归过滤敏感字段。
///
/// 做什么：把键名里含有 password / token 等关键字的值替换成 `***`。
/// 为什么递归：敏感字段可能藏在嵌套对象或数组里，只处理第一层是不够的。
fn sanitize(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let mut output = serde_json::Map::new();
            for (key, item) in map {
                let lower = key.to_lowercase();
                if SENSITIVE_KEYS.iter().any(|needle| lower.contains(needle)) {
                    output.insert(key, serde_json::Value::String("***".to_string()));
                } else {
                    output.insert(key, sanitize(item));
                }
            }
            serde_json::Value::Object(output)
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(sanitize).collect())
        }
        other => other,
    }
}

/// 简单的 URL 解码（处理 `%20` 这类转义）。
///
/// 为什么自己写：`percent-encoding` 依赖没有直接引入，而 query 参数解码逻辑很简单。
fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    Err(_) => {
                        out.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 敏感字段被过滤() {
        let value = serde_json::json!({
            "username": "admin",
            "password": "admin123456",
            "Authorization": "Bearer xxx",
            "nested": { "access_token": "abc", "keep": "ok" },
            "list": [{ "pwd": "123" }]
        });
        let sanitized = sanitize(value);
        let text = sanitized.to_string();
        assert!(!text.contains("admin123456"));
        assert!(!text.contains("Bearer xxx"));
        assert!(!text.contains("abc"));
        assert!(text.contains("admin"));
        assert!(text.contains("ok"));
    }

    #[test]
    fn 参数摘要包含查询串与请求体() {
        let summary = build_params(
            "keyword=zhang&status=1",
            r#"{"nickname":"张三","password":"x"}"#,
        );
        assert!(summary.contains("keyword"));
        assert!(summary.contains("zhang"));
        assert!(summary.contains("nickname"));
        assert!(!summary.contains("\"x\""));
    }

    #[test]
    fn 模块与动作推断() {
        let (module, action) = describe("POST", "/api/users");
        assert_eq!(module, "用户管理");
        assert_eq!(action, "新增");
        let (module, action) = describe("GET", "/api/auth/profile");
        assert_eq!(module, "认证");
        assert_eq!(action, "查询");
    }
}
