//! 在架构中的位置：**进程入口**。整个后端就这几十行启动代码。
//! 初学者先看这里：启动顺序很重要——
//!   1) 初始化日志（tracing）；
//!   2) 读配置（`.env` + `config/datasources.toml`）；
//!   3) 建连接池 + 跑迁移（`bootstrap`）；
//!   4) 组装路由；
//!   5) 监听端口。
//!   迁移失败时直接退出，**不会**让服务半启动。
//! 用到的 API / 关键依赖：`tokio`（异步运行时）、`axum::serve`（HTTP 服务）、
//!   `tracing_subscriber`（日志）。

use management_backend::config::{load_datasources, AppConfig};
use management_backend::{bootstrap, build_app};

/// 进程主函数。
///
/// 做什么：按顺序完成启动四步，然后阻塞在 HTTP 服务上。
/// 为什么用 `#[tokio::main]`：Axum 是异步框架，必须运行在 Tokio 异步运行时里；
///   这个宏会生成一个多线程运行时并把 `async fn main` 跑起来。
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1) 初始化日志。RUST_LOG=info 可以调整日志级别。
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "management_backend=info,tower_http=info".into()),
        )
        .init();

    // 2) 读配置。
    let config = AppConfig::from_env()?;
    let (default_datasource, datasources) = load_datasources(&config.datasources_file)?;

    // 生产环境不允许使用默认密钥启动，否则任何人都能伪造 Token。
    if config.is_production() && config.jwt_secret == "change-me-to-a-long-random-string" {
        return Err("生产环境必须配置独立的 JWT_SECRET".into());
    }

    // 3) 建连接池 + 跑迁移（失败直接退出，不监听端口）。
    let state = bootstrap(config.clone(), datasources, default_datasource).await?;

    // 4) 组装路由。
    let app = build_app(state);

    // 5) 监听端口。
    let address = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&address).await?;
    tracing::info!(address = %address, "MCode 管理框架后端已启动");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("后端已优雅退出");
    Ok(())
}

/// 等待 Ctrl+C 信号，实现优雅退出。
///
/// 做什么：收到退出信号后让 `axum::serve` 停止接收新连接。
/// 为什么需要优雅退出：直接 kill 进程可能让正在写库的请求被中断。
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("无法注册 Ctrl+C 处理器");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("无法注册 SIGTERM 处理器")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("收到退出信号，开始优雅关闭");
}
