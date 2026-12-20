//! 在架构中的位置：请求日志中间件。
//! 初学者先看这里：把「谁在什么时候调了哪个接口、耗时多少、结果如何」打到服务端日志里，
//!   排查线上问题时第一眼要看的就是它。
//! 用到的 API / 关键依赖：`axum::middleware::Next`、`tracing`。

use std::time::Instant;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

/// 请求日志中间件。
///
/// 做什么：记录方法、路径、状态码、耗时。
/// 为什么用 `tracing` 而不是 `println!`：`tracing` 有级别（info/warn/error），
///   而且可以被 `tracing_subscriber` 按环境变量过滤，生产环境可以把 info 关掉。
pub async fn request_log(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let uri = request.uri().clone();
    let started = Instant::now();

    let response = next.run(request).await;

    tracing::info!(
        method = %method,
        path = %uri.path(),
        status = response.status().as_u16(),
        duration_ms = started.elapsed().as_millis() as i64,
        "请求处理完成"
    );

    response
}
