//! 在架构中的位置：菜单表的数据访问（`sys_menu` / `sys_role_menu`）。
//! 初学者先看这里：菜单表是「菜单与权限的唯一来源」——既能生成前端路由树，
//!   又能通过按钮（F）类型的菜单定义权限码。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::{last_inserted_id, DataSource};
use crate::error::AppError;
use crate::models::common::{like_pattern, now_string};
use crate::models::menu::MenuQuery;

/// 菜单表的一行。
#[derive(Debug, Clone)]
pub struct MenuRow {
    /// 菜单 id。
    pub id: i64,
    /// 父菜单 id，0 表示顶级。
    pub parent_id: i64,
    /// 菜单名称。
    pub menu_name: String,
    /// 菜单类型：M=目录 C=菜单 F=按钮。
    pub menu_type: String,
    /// 路由地址。
    pub path: Option<String>,
    /// 组件路径。
    pub component: Option<String>,
    /// 重定向地址。
    pub redirect: Option<String>,
    /// 图标名。
    pub icon: Option<String>,
    /// 权限码。
    pub permission: Option<String>,
    /// 同级排序号。
    pub sort_order: i64,
    /// 是否显示在侧边栏：1=显示 0=隐藏。
    pub visible: i64,
    /// 是否缓存组件。
    pub keep_alive: i64,
    /// 是否总是显示父级。
    pub always_show: i64,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 创建时间。
    pub created_at: Option<String>,
}

impl MenuRow {
    /// 把数据库行映射成结构体。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            parent_id: row.try_get("parent_id")?,
            menu_name: row.try_get("menu_name")?,
            menu_type: row.try_get("menu_type")?,
            path: row.try_get::<Option<String>, _>("path")?,
            component: row.try_get::<Option<String>, _>("component")?,
            redirect: row.try_get::<Option<String>, _>("redirect")?,
            icon: row.try_get::<Option<String>, _>("icon")?,
            permission: row.try_get::<Option<String>, _>("permission")?,
            sort_order: row.try_get("sort_order")?,
            visible: row.try_get("visible")?,
            keep_alive: row.try_get("keep_alive")?,
            always_show: row.try_get("always_show")?,
            status: row.try_get("status")?,
            created_at: row.try_get::<Option<String>, _>("created_at")?,
        })
    }
}

/// 菜单列表的查询列。
const MENU_SELECT: &str = "SELECT id, parent_id, menu_name, menu_type, path, component, redirect, \
     icon, permission, sort_order, visible, keep_alive, always_show, status, created_at FROM sys_menu";

/// 查询菜单列表（扁平，供管理页表格使用）。
pub async fn list_menus(ds: &DataSource, query: &MenuQuery) -> Result<Vec<MenuRow>, AppError> {
    let sql = ds.sql(&format!(
        "{MENU_SELECT} WHERE (? = '' OR menu_name LIKE ? OR permission LIKE ?) \
         AND (? = -1 OR status = ?) AND (? = '' OR menu_type = ?) \
         ORDER BY sort_order ASC, id ASC"
    ));
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let status = query.status.unwrap_or(-1);
    let menu_type = query.menu_type.clone().unwrap_or_default();

    let rows = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(status)
        .bind(status)
        .bind(menu_type)
        .fetch_all(&ds.pool)
        .await?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(MenuRow::from_row(&row)?);
    }
    Ok(result)
}

/// 查询全部启用中的菜单（生成路由树 / 菜单树时使用）。
pub async fn list_enabled_menus(ds: &DataSource) -> Result<Vec<MenuRow>, AppError> {
    let sql = ds.sql(&format!(
        "{MENU_SELECT} WHERE status = 1 ORDER BY sort_order ASC, id ASC"
    ));
    let rows = sqlx::query(&sql).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(MenuRow::from_row(&row)?);
    }
    Ok(result)
}

/// 查询全部菜单（不限状态，用于角色分配时看全量）。
pub async fn list_all_menus(ds: &DataSource) -> Result<Vec<MenuRow>, AppError> {
    let sql = ds.sql(&format!("{MENU_SELECT} ORDER BY sort_order ASC, id ASC"));
    let rows = sqlx::query(&sql).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(MenuRow::from_row(&row)?);
    }
    Ok(result)
}

/// 按 id 查菜单。
pub async fn find_menu_by_id(ds: &DataSource, id: i64) -> Result<Option<MenuRow>, AppError> {
    let sql = ds.sql(&format!("{MENU_SELECT} WHERE id = ?"));
    let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
    match row {
        Some(row) => Ok(Some(MenuRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 统计某个菜单的直接子节点数量（删除前检查用）。
pub async fn count_children(ds: &DataSource, id: i64) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(*) FROM sys_menu WHERE parent_id = ?");
    let row = sqlx::query(&sql).bind(id).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 新增菜单，返回新菜单 id。
#[allow(clippy::too_many_arguments)]
pub async fn insert_menu(
    ds: &DataSource,
    parent_id: i64,
    menu_name: &str,
    menu_type: &str,
    path: Option<&str>,
    component: Option<&str>,
    redirect: Option<&str>,
    icon: Option<&str>,
    permission: Option<&str>,
    sort_order: i64,
    visible: i64,
    keep_alive: i64,
    always_show: i64,
    status: i64,
) -> Result<i64, AppError> {
    let sql = ds.sql(
        "INSERT INTO sys_menu (parent_id, menu_name, menu_type, path, component, redirect, icon, \
         permission, sort_order, visible, keep_alive, always_show, status, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    );
    let now = now_string();
    let mut tx = ds.pool.begin().await?;
    sqlx::query(&sql)
        .bind(parent_id)
        .bind(menu_name)
        .bind(menu_type)
        .bind(path)
        .bind(component)
        .bind(redirect)
        .bind(icon)
        .bind(permission)
        .bind(sort_order)
        .bind(visible)
        .bind(keep_alive)
        .bind(always_show)
        .bind(status)
        .bind(now.clone())
        .bind(now)
        .execute(&mut *tx)
        .await?;
    let id = last_inserted_id(ds.kind, &mut tx).await?;
    tx.commit().await?;
    Ok(id)
}

/// 修改菜单。
#[allow(clippy::too_many_arguments)]
pub async fn update_menu(
    ds: &DataSource,
    id: i64,
    parent_id: i64,
    menu_name: &str,
    menu_type: &str,
    path: Option<&str>,
    component: Option<&str>,
    redirect: Option<&str>,
    icon: Option<&str>,
    permission: Option<&str>,
    sort_order: i64,
    visible: i64,
    keep_alive: i64,
    always_show: i64,
    status: i64,
) -> Result<bool, AppError> {
    let sql = ds.sql(
        "UPDATE sys_menu SET parent_id = ?, menu_name = ?, menu_type = ?, path = ?, component = ?, \
         redirect = ?, icon = ?, permission = ?, sort_order = ?, visible = ?, keep_alive = ?, \
         always_show = ?, status = ?, updated_at = ? WHERE id = ?",
    );
    let result = sqlx::query(&sql)
        .bind(parent_id)
        .bind(menu_name)
        .bind(menu_type)
        .bind(path)
        .bind(component)
        .bind(redirect)
        .bind(icon)
        .bind(permission)
        .bind(sort_order)
        .bind(visible)
        .bind(keep_alive)
        .bind(always_show)
        .bind(status)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// 删除菜单。
pub async fn delete_menu(ds: &DataSource, id: i64) -> Result<bool, AppError> {
    let sql = ds.sql("DELETE FROM sys_menu WHERE id = ?");
    let result = sqlx::query(&sql).bind(id).execute(&ds.pool).await?;
    Ok(result.rows_affected() > 0)
}

/// 统计菜单总数（仪表盘用）。
pub async fn count_menus(ds: &DataSource) -> Result<i64, AppError> {
    let sql = ds.sql("SELECT COUNT(*) FROM sys_menu");
    let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
    Ok(row.try_get::<i64, _>(0)?)
}
