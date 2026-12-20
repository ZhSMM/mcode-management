//! 在架构中的位置：操作日志表的数据访问（`operation_log`）。
//! 初学者先看这里：这个模块操作的是 **analytics 数据源**（另一个数据库文件），
//!   用来演示「一次请求里跨越多个数据源」。业务表在 primary，日志表在 analytics，
//!   两者有各自独立的迁移历史，互不影响。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::common::{like_pattern, now_string};
use crate::models::operation_log::OperationLogQuery;

/// 操作日志表的一行。
#[derive(Debug, Clone)]
pub struct OperationLogRow {
    /// 主键 id。
    pub id: i64,
    /// 操作人。
    pub username: Option<String>,
    /// 模块。
    pub module: Option<String>,
    /// 动作。
    pub action: Option<String>,
    /// HTTP 方法。
    pub method: Option<String>,
    /// 请求路径。
    pub path: Option<String>,
    /// 来源 IP。
    pub ip: Option<String>,
    /// 请求参数摘要。
    pub params: Option<String>,
    /// 是否成功：1=成功 0=失败。
    pub success: i64,
    /// 耗时（毫秒）。
    pub duration_ms: i64,
    /// 发生时间。
    pub created_at: Option<String>,
}

impl OperationLogRow {
    /// 把数据库行映射成结构体。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            username: row.try_get::<Option<String>, _>("username")?,
            module: row.try_get::<Option<String>, _>("module")?,
            action: row.try_get::<Option<String>, _>("action")?,
            method: row.try_get::<Option<String>, _>("method")?,
            path: row.try_get::<Option<String>, _>("path")?,
            ip: row.try_get::<Option<String>, _>("ip")?,
            params: row.try_get::<Option<String>, _>("params")?,
            success: row.try_get("success")?,
            duration_ms: row.try_get("duration_ms")?,
            created_at: row.try_get::<Option<String>, _>("created_at")?,
        })
    }
}

/// 写入一条操作日志。
#[allow(clippy::too_many_arguments)]
pub async fn insert_operation_log(
    ds: &DataSource,
    username: Option<&str>,
    module: Option<&str>,
    action: Option<&str>,
    method: Option<&str>,
    path: Option<&str>,
    ip: Option<&str>,
    params: Option<&str>,
    success: i64,
    duration_ms: i64,
) -> Result<(), AppError> {
    let sql = ds.sql(
        "INSERT INTO operation_log (username, module, action, method, path, ip, params, success, duration_ms, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    );
    sqlx::query(&sql)
        .bind(username)
        .bind(module)
        .bind(action)
        .bind(method)
        .bind(path)
        .bind(ip)
        .bind(params)
        .bind(success)
        .bind(duration_ms)
        .bind(now_string())
        .execute(&ds.pool)
        .await?;
    Ok(())
}

/// 统计操作日志数量。
pub async fn count_operation_logs(
    ds: &DataSource,
    query: &OperationLogQuery,
) -> Result<i64, AppError> {
    let sql = ds.sql(
        "SELECT COUNT(*) FROM operation_log \
         WHERE (? = '' OR username LIKE ? OR module LIKE ? OR path LIKE ?) \
           AND (? = -1 OR success = ?)",
    );
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let success = query.success.unwrap_or(-1);

    let row = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern.clone())
        .bind(pattern)
        .bind(success)
        .bind(success)
        .fetch_one(&ds.pool)
        .await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 分页查询操作日志。
pub async fn list_operation_logs(
    ds: &DataSource,
    query: &OperationLogQuery,
) -> Result<Vec<OperationLogRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, username, module, action, method, path, ip, params, success, duration_ms, created_at \
         FROM operation_log \
         WHERE (? = '' OR username LIKE ? OR module LIKE ? OR path LIKE ?) \
           AND (? = -1 OR success = ?) \
         ORDER BY id DESC LIMIT ? OFFSET ?",
    );
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let success = query.success.unwrap_or(-1);

    let rows = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern.clone())
        .bind(pattern)
        .bind(success)
        .bind(success)
        .bind(query.limit())
        .bind(query.offset())
        .fetch_all(&ds.pool)
        .await?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(OperationLogRow::from_row(&row)?);
    }
    Ok(result)
}

/// 查询最近 N 条操作日志（仪表盘用）。
pub async fn list_recent_operation_logs(
    ds: &DataSource,
    limit: i64,
) -> Result<Vec<OperationLogRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, username, module, action, method, path, ip, params, success, duration_ms, created_at \
         FROM operation_log ORDER BY id DESC LIMIT ?",
    );
    let rows = sqlx::query(&sql).bind(limit).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(OperationLogRow::from_row(&row)?);
    }
    Ok(result)
}
