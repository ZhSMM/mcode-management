//! 在架构中的位置：字典表的数据访问（`sys_dict_type` / `sys_dict_item`）。
//! 初学者先看这里：字典分「类型」和「数据项」两张表。类型是分组（如「用户状态」），
//!   数据项是具体的键值对（如「正常=1」「停用=0」）。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::{last_inserted_id, DataSource};
use crate::error::AppError;
use crate::models::common::{like_pattern, now_string};
use crate::models::dict::{DictItemQuery, DictTypeQuery};

/// 字典类型的一行。
#[derive(Debug, Clone)]
pub struct DictTypeRow {
    /// 主键 id。
    pub id: i64,
    /// 字典名称。
    pub dict_name: String,
    /// 字典类型编码。
    pub dict_type: String,
    /// 状态。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 创建时间。
    pub created_at: Option<String>,
}

impl DictTypeRow {
    /// 把数据库行映射成结构体。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            dict_name: row.try_get("dict_name")?,
            dict_type: row.try_get("dict_type")?,
            status: row.try_get("status")?,
            remark: row
                .try_get::<Option<String>, _>("remark")?
                .unwrap_or_default(),
            created_at: row.try_get::<Option<String>, _>("created_at")?,
        })
    }
}

/// 字典项的一行。
#[derive(Debug, Clone)]
pub struct DictItemRow {
    /// 主键 id。
    pub id: i64,
    /// 所属字典类型编码。
    pub dict_type: String,
    /// 显示文本。
    pub label: String,
    /// 存储值。
    pub value: String,
    /// 排序号。
    pub sort_order: i64,
    /// 状态。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 创建时间。
    pub created_at: Option<String>,
}

impl DictItemRow {
    /// 把数据库行映射成结构体。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            dict_type: row.try_get("dict_type")?,
            label: row.try_get("label")?,
            value: row.try_get("value")?,
            sort_order: row.try_get("sort_order")?,
            status: row.try_get("status")?,
            remark: row
                .try_get::<Option<String>, _>("remark")?
                .unwrap_or_default(),
            created_at: row.try_get::<Option<String>, _>("created_at")?,
        })
    }
}

/// 统计字典类型数量。
pub async fn count_dict_types(ds: &DataSource, query: &DictTypeQuery) -> Result<i64, AppError> {
    let sql = ds.sql(
        "SELECT COUNT(*) FROM sys_dict_type \
         WHERE (? = '' OR dict_name LIKE ? OR dict_type LIKE ?) AND (? = -1 OR status = ?)",
    );
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let status = query.status.unwrap_or(-1);

    let row = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(status)
        .bind(status)
        .fetch_one(&ds.pool)
        .await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 分页查询字典类型。
pub async fn list_dict_types(
    ds: &DataSource,
    query: &DictTypeQuery,
) -> Result<Vec<DictTypeRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, dict_name, dict_type, status, remark, created_at FROM sys_dict_type \
         WHERE (? = '' OR dict_name LIKE ? OR dict_type LIKE ?) AND (? = -1 OR status = ?) \
         ORDER BY id ASC LIMIT ? OFFSET ?",
    );
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let status = query.status.unwrap_or(-1);

    let rows = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(status)
        .bind(status)
        .bind(query.limit())
        .bind(query.offset())
        .fetch_all(&ds.pool)
        .await?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(DictTypeRow::from_row(&row)?);
    }
    Ok(result)
}

/// 按 id 查字典类型。
pub async fn find_dict_type_by_id(
    ds: &DataSource,
    id: i64,
) -> Result<Option<DictTypeRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, dict_name, dict_type, status, remark, created_at FROM sys_dict_type WHERE id = ?",
    );
    let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
    match row {
        Some(row) => Ok(Some(DictTypeRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 按类型编码查字典类型（判断是否重复用）。
pub async fn find_dict_type_by_code(
    ds: &DataSource,
    dict_type: &str,
) -> Result<Option<DictTypeRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, dict_name, dict_type, status, remark, created_at FROM sys_dict_type WHERE dict_type = ?",
    );
    let row = sqlx::query(&sql)
        .bind(dict_type)
        .fetch_optional(&ds.pool)
        .await?;
    match row {
        Some(row) => Ok(Some(DictTypeRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 新增字典类型。
pub async fn insert_dict_type(
    ds: &DataSource,
    dict_name: &str,
    dict_type: &str,
    status: i64,
    remark: &str,
) -> Result<i64, AppError> {
    let sql = ds.sql(
        "INSERT INTO sys_dict_type (dict_name, dict_type, status, remark, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    );
    let now = now_string();
    let mut tx = ds.pool.begin().await?;
    sqlx::query(&sql)
        .bind(dict_name)
        .bind(dict_type)
        .bind(status)
        .bind(remark)
        .bind(now.clone())
        .bind(now)
        .execute(&mut *tx)
        .await?;
    let id = last_inserted_id(ds.kind, &mut tx).await?;
    tx.commit().await?;
    Ok(id)
}

/// 修改字典类型。
pub async fn update_dict_type(
    ds: &DataSource,
    id: i64,
    dict_name: &str,
    status: i64,
    remark: &str,
) -> Result<bool, AppError> {
    let sql = ds.sql(
        "UPDATE sys_dict_type SET dict_name = ?, status = ?, remark = ?, updated_at = ? WHERE id = ?",
    );
    let result = sqlx::query(&sql)
        .bind(dict_name)
        .bind(status)
        .bind(remark)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// 删除字典类型（同时删除它的数据项）。
pub async fn delete_dict_type(ds: &DataSource, id: i64) -> Result<bool, AppError> {
    let delete_items = ds.sql("DELETE FROM sys_dict_item WHERE dict_type = (SELECT dict_type FROM sys_dict_type WHERE id = ?)");
    let delete_type = ds.sql("DELETE FROM sys_dict_type WHERE id = ?");

    let mut tx = ds.pool.begin().await?;
    sqlx::query(&delete_items)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let result = sqlx::query(&delete_type).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

/// 统计字典项数量。
pub async fn count_dict_items(ds: &DataSource, query: &DictItemQuery) -> Result<i64, AppError> {
    let sql = ds.sql(
        "SELECT COUNT(*) FROM sys_dict_item \
         WHERE (? = '' OR dict_type = ?) AND (? = '' OR label LIKE ? OR value LIKE ?) \
           AND (? = -1 OR status = ?)",
    );
    let dict_type = query.dict_type.clone().unwrap_or_default();
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let status = query.status.unwrap_or(-1);

    let row = sqlx::query(&sql)
        .bind(dict_type.clone())
        .bind(dict_type)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(status)
        .bind(status)
        .fetch_one(&ds.pool)
        .await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 分页查询字典项。
pub async fn list_dict_items(
    ds: &DataSource,
    query: &DictItemQuery,
) -> Result<Vec<DictItemRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, dict_type, label, value, sort_order, status, remark, created_at FROM sys_dict_item \
         WHERE (? = '' OR dict_type = ?) AND (? = '' OR label LIKE ? OR value LIKE ?) \
           AND (? = -1 OR status = ?) \
         ORDER BY dict_type ASC, sort_order ASC, id ASC LIMIT ? OFFSET ?",
    );
    let dict_type = query.dict_type.clone().unwrap_or_default();
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let status = query.status.unwrap_or(-1);

    let rows = sqlx::query(&sql)
        .bind(dict_type.clone())
        .bind(dict_type)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(status)
        .bind(status)
        .bind(query.limit())
        .bind(query.offset())
        .fetch_all(&ds.pool)
        .await?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(DictItemRow::from_row(&row)?);
    }
    Ok(result)
}

/// 按类型编码查启用中的字典项（前端下拉框用）。
pub async fn list_enabled_items_by_type(
    ds: &DataSource,
    dict_type: &str,
) -> Result<Vec<DictItemRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, dict_type, label, value, sort_order, status, remark, created_at FROM sys_dict_item \
         WHERE dict_type = ? AND status = 1 ORDER BY sort_order ASC, id ASC",
    );
    let rows = sqlx::query(&sql)
        .bind(dict_type)
        .fetch_all(&ds.pool)
        .await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(DictItemRow::from_row(&row)?);
    }
    Ok(result)
}

/// 按 id 查字典项。
pub async fn find_dict_item_by_id(
    ds: &DataSource,
    id: i64,
) -> Result<Option<DictItemRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, dict_type, label, value, sort_order, status, remark, created_at FROM sys_dict_item WHERE id = ?",
    );
    let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
    match row {
        Some(row) => Ok(Some(DictItemRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 新增字典项。
pub async fn insert_dict_item(
    ds: &DataSource,
    dict_type: &str,
    label: &str,
    value: &str,
    sort_order: i64,
    status: i64,
    remark: &str,
) -> Result<i64, AppError> {
    let sql = ds.sql(
        "INSERT INTO sys_dict_item (dict_type, label, value, sort_order, status, remark, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    );
    let now = now_string();
    let mut tx = ds.pool.begin().await?;
    sqlx::query(&sql)
        .bind(dict_type)
        .bind(label)
        .bind(value)
        .bind(sort_order)
        .bind(status)
        .bind(remark)
        .bind(now.clone())
        .bind(now)
        .execute(&mut *tx)
        .await?;
    let id = last_inserted_id(ds.kind, &mut tx).await?;
    tx.commit().await?;
    Ok(id)
}

/// 修改字典项。
pub async fn update_dict_item(
    ds: &DataSource,
    id: i64,
    label: &str,
    value: &str,
    sort_order: i64,
    status: i64,
    remark: &str,
) -> Result<bool, AppError> {
    let sql = ds.sql(
        "UPDATE sys_dict_item SET label = ?, value = ?, sort_order = ?, status = ?, remark = ?, updated_at = ? WHERE id = ?",
    );
    let result = sqlx::query(&sql)
        .bind(label)
        .bind(value)
        .bind(sort_order)
        .bind(status)
        .bind(remark)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// 删除字典项。
pub async fn delete_dict_item(ds: &DataSource, id: i64) -> Result<bool, AppError> {
    let sql = ds.sql("DELETE FROM sys_dict_item WHERE id = ?");
    let result = sqlx::query(&sql).bind(id).execute(&ds.pool).await?;
    Ok(result.rows_affected() > 0)
}

/// 统计字典类型总数（仪表盘用）。
pub async fn count_dict_types_total(ds: &DataSource) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(*) FROM sys_dict_type");
    let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}
