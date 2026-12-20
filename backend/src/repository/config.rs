//! 在架构中的位置：参数配置表的数据访问（`sys_config`）。
//! 初学者先看这里：参数配置是最简单的「键值对」表，CRUD 套路与其他模块一致。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::{last_inserted_id, DataSource};
use crate::error::AppError;
use crate::models::common::{like_pattern, now_string};
use crate::models::config::ConfigQuery;

/// 参数配置表的一行。
#[derive(Debug, Clone)]
pub struct ConfigRow {
    /// 主键 id。
    pub id: i64,
    /// 参数名（键）。
    pub config_key: String,
    /// 参数值。
    pub config_value: Option<String>,
    /// 参数显示名。
    pub config_name: Option<String>,
    /// 备注。
    pub remark: String,
    /// 创建时间。
    pub created_at: Option<String>,
}

impl ConfigRow {
    /// 把数据库行映射成结构体。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            config_key: row.try_get("config_key")?,
            config_value: row.try_get::<Option<String>, _>("config_value")?,
            config_name: row.try_get::<Option<String>, _>("config_name")?,
            remark: row
                .try_get::<Option<String>, _>("remark")?
                .unwrap_or_default(),
            created_at: row.try_get::<Option<String>, _>("created_at")?,
        })
    }
}

/// 统计参数数量。
pub async fn count_configs(ds: &DataSource, query: &ConfigQuery) -> Result<i64, AppError> {
    let sql = ds.sql(
        "SELECT COUNT(*) FROM sys_config WHERE (? = '' OR config_key LIKE ? OR config_name LIKE ?)",
    );
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);

    let row = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .fetch_one(&ds.pool)
        .await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 分页查询参数列表。
pub async fn list_configs(
    ds: &DataSource,
    query: &ConfigQuery,
) -> Result<Vec<ConfigRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, config_key, config_value, config_name, remark, created_at FROM sys_config \
         WHERE (? = '' OR config_key LIKE ? OR config_name LIKE ?) \
         ORDER BY id ASC LIMIT ? OFFSET ?",
    );
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);

    let rows = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(query.limit())
        .bind(query.offset())
        .fetch_all(&ds.pool)
        .await?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(ConfigRow::from_row(&row)?);
    }
    Ok(result)
}

/// 按 id 查参数。
pub async fn find_config_by_id(ds: &DataSource, id: i64) -> Result<Option<ConfigRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, config_key, config_value, config_name, remark, created_at FROM sys_config WHERE id = ?",
    );
    let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
    match row {
        Some(row) => Ok(Some(ConfigRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 按参数名查参数（读取单个配置值用）。
pub async fn find_config_by_key(
    ds: &DataSource,
    config_key: &str,
) -> Result<Option<ConfigRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, config_key, config_value, config_name, remark, created_at FROM sys_config WHERE config_key = ?",
    );
    let row = sqlx::query(&sql)
        .bind(config_key)
        .fetch_optional(&ds.pool)
        .await?;
    match row {
        Some(row) => Ok(Some(ConfigRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 新增参数。
pub async fn insert_config(
    ds: &DataSource,
    config_key: &str,
    config_value: Option<&str>,
    config_name: Option<&str>,
    remark: &str,
) -> Result<i64, AppError> {
    let sql = ds.sql(
        "INSERT INTO sys_config (config_key, config_value, config_name, remark, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    );
    let now = now_string();
    let mut tx = ds.pool.begin().await?;
    sqlx::query(&sql)
        .bind(config_key)
        .bind(config_value)
        .bind(config_name)
        .bind(remark)
        .bind(now.clone())
        .bind(now)
        .execute(&mut *tx)
        .await?;
    let id = last_inserted_id(ds.kind, &mut tx).await?;
    tx.commit().await?;
    Ok(id)
}

/// 修改参数。
pub async fn update_config(
    ds: &DataSource,
    id: i64,
    config_value: Option<&str>,
    config_name: Option<&str>,
    remark: &str,
) -> Result<bool, AppError> {
    let sql = ds.sql(
        "UPDATE sys_config SET config_value = ?, config_name = ?, remark = ?, updated_at = ? WHERE id = ?",
    );
    let result = sqlx::query(&sql)
        .bind(config_value)
        .bind(config_name)
        .bind(remark)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// 删除参数。
pub async fn delete_config(ds: &DataSource, id: i64) -> Result<bool, AppError> {
    let sql = ds.sql("DELETE FROM sys_config WHERE id = ?");
    let result = sqlx::query(&sql).bind(id).execute(&ds.pool).await?;
    Ok(result.rows_affected() > 0)
}

/// 统计参数总数（仪表盘用）。
pub async fn count_configs_total(ds: &DataSource) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(*) FROM sys_config");
    let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}
