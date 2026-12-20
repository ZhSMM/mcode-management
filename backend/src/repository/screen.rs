//! 在架构中的位置：监控大屏的数据访问层。
//! 初学者先看这里：这个模块只做「聚合统计」，全部基于 **analytics 数据源**的
//!   `operation_log` 表（系统的真实请求记录）。
//!   注意：跨引擎兼容的坑 —— `AVG()` / `SUM()` 在三种数据库里返回类型不同
//!   （MySQL 的 SUM 返回 DECIMAL，PostgreSQL 的 AVG 返回 NUMERIC），
//!   所以「平均耗时」我们**取一批行在 Rust 里自己算**，保证三种引擎结果一致。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::DataSource;
use crate::error::AppError;

/// 统计操作日志总条数（= 系统累计请求数）。
pub async fn count_total_logs(ds: &DataSource) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(*) FROM operation_log");
    let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 统计失败请求条数。
pub async fn count_failed_logs(ds: &DataSource) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(*) FROM operation_log WHERE success = 0");
    let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 统计最近出现过的不同操作人数量（当作「在线用户数」）。
pub async fn count_distinct_users(ds: &DataSource) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(DISTINCT username) FROM operation_log");
    let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 按模块分组统计请求数（模块排行）。
///
/// 返回 `(模块名, 次数)`，按次数倒序，最多 `limit` 条。
pub async fn top_modules(ds: &DataSource, limit: i64) -> Result<Vec<(String, i64)>, AppError> {
    let sql = ds.sql(
        "SELECT module, COUNT(*) AS cnt FROM operation_log \
         WHERE module IS NOT NULL GROUP BY module ORDER BY cnt DESC LIMIT ?",
    );
    let rows = sqlx::query(&sql).bind(limit).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in &rows {
        let module: String = row.try_get("module")?;
        let cnt: i64 = row.try_get("cnt")?;
        result.push((module, cnt));
    }
    Ok(result)
}

/// 按 HTTP 方法分组统计请求数（饼图）。
pub async fn method_distribution(ds: &DataSource) -> Result<Vec<(String, i64)>, AppError> {
    let sql = ds.sql(
        "SELECT method, COUNT(*) AS cnt FROM operation_log \
         WHERE method IS NOT NULL GROUP BY method ORDER BY cnt DESC",
    );
    let rows = sqlx::query(&sql).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in &rows {
        let method: String = row.try_get("method")?;
        let cnt: i64 = row.try_get("cnt")?;
        result.push((method, cnt));
    }
    Ok(result)
}

/// 取最近 N 条日志的耗时（毫秒），用于在 Rust 里算平均值。
///
/// 为什么不在 SQL 里写 `AVG(duration_ms)`：三种数据库的 AVG 返回类型不一致，
///   用 SQLx 的 `Any` 驱动时类型映射不统一，容易在 MySQL/PostgreSQL 上报类型错误。
///   取回原始值自己算，既简单又跨引擎一致。
pub async fn recent_durations(ds: &DataSource, limit: i64) -> Result<Vec<i64>, AppError> {
    let sql = ds.sql("SELECT duration_ms FROM operation_log ORDER BY id DESC LIMIT ?");
    let rows = sqlx::query(&sql).bind(limit).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in &rows {
        result.push(row.try_get::<i64, _>("duration_ms")?);
    }
    Ok(result)
}

/// 统计每个模块的最近一次请求时间（真实数据，用于「服务状态」列表的活跃度）。
pub async fn latest_activity(ds: &DataSource) -> Result<Vec<(String, String)>, AppError> {
    let sql = ds.sql(
        "SELECT module, MAX(created_at) AS last_time FROM operation_log \
         WHERE module IS NOT NULL GROUP BY module",
    );
    let rows: Vec<AnyRow> = sqlx::query(&sql).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in &rows {
        let module: String = row.try_get("module")?;
        let last_time: Option<String> = row.try_get("last_time")?;
        result.push((module, last_time.unwrap_or_default()));
    }
    Ok(result)
}
