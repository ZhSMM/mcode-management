//! 在架构中的位置：部门表的数据访问（`sys_dept`）。
//! 初学者先看这里：部门是一棵树（`parent_id = 0` 表示根部门），
//!   用户挂在部门下，前端展示时经常需要「部门名称」。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::DataSource;
use crate::error::AppError;

/// 部门表的一行。
#[derive(Debug, Clone)]
pub struct DeptRow {
    /// 部门 id。
    pub id: i64,
    /// 父部门 id。
    pub parent_id: i64,
    /// 部门名称。
    pub dept_name: String,
    /// 部门编码。
    pub dept_code: Option<String>,
    /// 排序号。
    pub sort_order: i64,
    /// 状态。
    pub status: i64,
    /// 创建时间。
    pub created_at: Option<String>,
}

impl DeptRow {
    /// 把数据库行映射成结构体。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            parent_id: row.try_get("parent_id")?,
            dept_name: row.try_get("dept_name")?,
            dept_code: row.try_get::<Option<String>, _>("dept_code")?,
            sort_order: row.try_get("sort_order")?,
            status: row.try_get("status")?,
            created_at: row.try_get::<Option<String>, _>("created_at")?,
        })
    }
}

/// 统计部门总数（仪表盘用）。
pub async fn count_depts(ds: &DataSource) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(*) FROM sys_dept");
    let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 查询全部部门。
pub async fn list_depts(ds: &DataSource) -> Result<Vec<DeptRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, parent_id, dept_name, dept_code, sort_order, status, created_at \
         FROM sys_dept ORDER BY sort_order ASC, id ASC",
    );
    let rows = sqlx::query(&sql).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(DeptRow::from_row(&row)?);
    }
    Ok(result)
}
