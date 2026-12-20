//! 在架构中的位置：角色表的数据访问（`sys_role` / `sys_role_menu`）。
//! 初学者先看这里：角色和菜单是多对多关系，中间表 `sys_role_menu` 存「角色能看哪些菜单」。
//!   一个菜单如果是「按钮（F）」类型，它的 `permission` 就是这个按钮对应的权限码。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::{last_inserted_id, DataSource};
use crate::error::AppError;
use crate::models::common::{like_pattern, now_string};
use crate::models::role::RoleQuery;

/// 角色表的一行。
#[derive(Debug, Clone)]
pub struct RoleRow {
    /// 角色 id。
    pub id: i64,
    /// 角色标识，例如 `admin`。
    pub role_code: String,
    /// 角色名称。
    pub role_name: String,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 创建时间。
    pub created_at: Option<String>,
    /// 该角色下的用户数量（部分查询才会带这个列，缺失时按 0 处理）。
    pub user_count: i64,
}

impl RoleRow {
    /// 把数据库行映射成结构体。
    ///
    /// 做什么：逐列 `try_get`；`user_count` 用 `unwrap_or(0)` 兜底，
    ///   因为只有「角色列表」那条 SQL 才带这个列，其他查询没有它。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            role_code: row.try_get("role_code")?,
            role_name: row.try_get("role_name")?,
            status: row.try_get("status")?,
            remark: row
                .try_get::<Option<String>, _>("remark")?
                .unwrap_or_default(),
            created_at: row.try_get::<Option<String>, _>("created_at")?,
            user_count: row
                .try_get::<Option<i64>, _>("user_count")
                .ok()
                .flatten()
                .unwrap_or(0),
        })
    }
}

/// 统计角色数量。
pub async fn count_roles(ds: &DataSource, query: &RoleQuery) -> Result<i64, AppError> {
    let sql = ds.sql(
        "SELECT COUNT(*) FROM sys_role \
         WHERE (? = '' OR role_code LIKE ? OR role_name LIKE ?) AND (? = -1 OR status = ?)",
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

/// 分页查询角色列表（附带每个角色的用户数量）。
pub async fn list_roles(ds: &DataSource, query: &RoleQuery) -> Result<Vec<RoleRow>, AppError> {
    let sql = ds.sql(
        "SELECT r.id, r.role_code, r.role_name, r.status, r.remark, r.created_at, \
                (SELECT COUNT(*) FROM sys_user_role ur WHERE ur.role_id = r.id) AS user_count \
         FROM sys_role r \
         WHERE (? = '' OR r.role_code LIKE ? OR r.role_name LIKE ?) AND (? = -1 OR r.status = ?) \
         ORDER BY r.id ASC LIMIT ? OFFSET ?",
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
        result.push(RoleRow::from_row(&row)?);
    }
    Ok(result)
}

/// 按 id 查角色。
pub async fn find_role_by_id(ds: &DataSource, id: i64) -> Result<Option<RoleRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, role_code, role_name, status, remark, created_at FROM sys_role WHERE id = ?",
    );
    let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
    match row {
        Some(row) => Ok(Some(RoleRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 按角色标识查角色。
pub async fn find_role_by_code(
    ds: &DataSource,
    role_code: &str,
) -> Result<Option<RoleRow>, AppError> {
    let sql = ds.sql(
        "SELECT id, role_code, role_name, status, remark, created_at FROM sys_role WHERE role_code = ?",
    );
    let row = sqlx::query(&sql)
        .bind(role_code)
        .fetch_optional(&ds.pool)
        .await?;
    match row {
        Some(row) => Ok(Some(RoleRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 新增角色，返回新角色 id。
pub async fn insert_role(
    ds: &DataSource,
    role_code: &str,
    role_name: &str,
    status: i64,
    remark: &str,
) -> Result<i64, AppError> {
    let sql = ds.sql(
        "INSERT INTO sys_role (role_code, role_name, status, remark, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    );
    let now = now_string();
    let mut tx = ds.pool.begin().await?;
    sqlx::query(&sql)
        .bind(role_code)
        .bind(role_name)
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

/// 修改角色。
pub async fn update_role(
    ds: &DataSource,
    id: i64,
    role_name: &str,
    status: i64,
    remark: &str,
) -> Result<bool, AppError> {
    let sql = ds.sql(
        "UPDATE sys_role SET role_name = ?, status = ?, remark = ?, updated_at = ? WHERE id = ?",
    );
    let result = sqlx::query(&sql)
        .bind(role_name)
        .bind(status)
        .bind(remark)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// 删除角色（同时清掉它的菜单授权）。
pub async fn delete_role(ds: &DataSource, id: i64) -> Result<bool, AppError> {
    let delete_menus = ds.sql("DELETE FROM sys_role_menu WHERE role_id = ?");
    let delete_role = ds.sql("DELETE FROM sys_role WHERE id = ?");

    let mut tx = ds.pool.begin().await?;
    sqlx::query(&delete_menus)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let result = sqlx::query(&delete_role).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

/// 查询角色已分配的菜单 id。
pub async fn list_menu_ids_of_role(ds: &DataSource, role_id: i64) -> Result<Vec<i64>, AppError> {
    let sql = ds.sql("SELECT menu_id FROM sys_role_menu WHERE role_id = ? ORDER BY menu_id ASC");
    let rows = sqlx::query(&sql).bind(role_id).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(row.try_get::<i64, _>(0)?);
    }
    Ok(result)
}

/// 覆盖式设置角色的菜单授权（先删后插，一个事务）。
pub async fn replace_role_menus(
    ds: &DataSource,
    role_id: i64,
    menu_ids: &[i64],
) -> Result<(), AppError> {
    let delete_sql = ds.sql("DELETE FROM sys_role_menu WHERE role_id = ?");
    let insert_sql = ds.sql("INSERT INTO sys_role_menu (role_id, menu_id) VALUES (?, ?)");

    let mut tx = ds.pool.begin().await?;
    sqlx::query(&delete_sql)
        .bind(role_id)
        .execute(&mut *tx)
        .await?;
    for menu_id in menu_ids {
        sqlx::query(&insert_sql)
            .bind(role_id)
            .bind(*menu_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
