//! 在架构中的位置：健康检查接口（公开）。
//! 初学者先看这里：健康检查用来回答「服务还活着吗？数据库连得上吗？」。
//!   它是公开接口（不需要登录），前端启动时、部署探针都会调它。
//! 用到的 API / 关键依赖：`axum::extract::State`、`serde::Serialize`。

use axum::extract::State;
use axum::Json;
use serde::Serialize;

use crate::error::AppError;
use crate::response::ApiResponse;
use crate::state::AppState;

/// 单个数据源的健康状态。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSourceHealth {
    /// 数据源名字。
    pub name: String,
    /// 数据库类型。
    pub kind: String,
    /// 是否可用（真正 ping 了一次数据库）。
    pub ok: bool,
}

/// 健康检查响应体。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthData {
    /// 总体状态：全部正常是 `ok`，有数据源不可用是 `degraded`。
    pub status: String,
    /// 后端版本号。
    pub version: String,
    /// 所有数据源的状态。
    pub datasources: Vec<DataSourceHealth>,
}

/// `GET /api/health`。
///
/// 做什么：逐个 ping 数据源，返回总体状态与明细。
/// 为什么真的要 ping：只看「配置存在」无法发现数据库已经挂了。
pub async fn health(
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<HealthData>>, AppError> {
    let mut datasources: Vec<DataSourceHealth> = Vec::with_capacity(state.registry.sources.len());

    for name in state.registry.names() {
        if let Some(ds) = state.registry.get(&name) {
            datasources.push(DataSourceHealth {
                name: ds.name.clone(),
                kind: ds.kind.as_str().to_string(),
                ok: ds.ping().await,
            });
        }
    }

    let all_ok = datasources.iter().all(|item| item.ok);
    Ok(Json(ApiResponse::ok(HealthData {
        status: if all_ok { "ok" } else { "degraded" }.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        datasources,
    })))
}
