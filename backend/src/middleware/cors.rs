//! 在架构中的位置：跨域（CORS）中间件。
//! 初学者先看这里：前端跑在 `http://localhost:5173`，后端跑在 `http://127.0.0.1:3000`，
//!   浏览器认为这是两个不同的源（origin = 协议 + 域名 + 端口），直接跨源请求会被浏览器拦下。
//!   CORS 响应头就是后端告诉浏览器「我允许这个前端页面来调我」的凭证。
//!   注意：配置里必须写**具体地址**而不是 `*`，因为前端会带 `Authorization` 请求头，
//!   而带凭证的请求不允许使用通配符来源。
//! 用到的 API / 关键依赖：`tower_http::cors::{CorsLayer, AllowOrigin}`、`axum::http::HeaderValue`。

use tower_http::cors::{AllowOrigin, Any, CorsLayer};

/// 根据配置的允许来源列表构造 CORS 层。
///
/// 做什么：把 `APP_CORS_ORIGINS` 里的地址转成 `AllowOrigin::list`；
///   列表为空时退回到 `Any`（方便本地调试）。
/// 为什么允许所有方法与请求头：前端可能用 GET/POST/PUT/DELETE，并会带 `Authorization` 头。
pub fn cors_layer(origins: &[String]) -> CorsLayer {
    // 注意：允许携带凭证（credentials）时**不能**用 `allow_methods(Any)` 或 `allow_headers(Any)`。
    // 浏览器 CORS 规范禁止「Allow-Credentials: true」与「Allow-Methods/Headers: *」同时出现，
    // tower-http 会在构造时直接 panic，所以这里显式列出方法与请求头。
    let base = CorsLayer::new()
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::DELETE,
            axum::http::Method::PATCH,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::header::ACCEPT,
        ]);

    let parsed: Vec<_> = origins
        .iter()
        .filter_map(|origin| origin.parse::<axum::http::HeaderValue>().ok())
        .collect();

    if parsed.is_empty() {
        base.allow_origin(Any)
    } else {
        base.allow_origin(AllowOrigin::list(parsed))
            .allow_credentials(true)
    }
}
