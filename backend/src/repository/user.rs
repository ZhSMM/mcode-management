//! 在架构中的位置：用户表的数据访问（`sys_user` / `sys_user_role`）。
//! 初学者先看这里：所有 SQL 都写成「`?` 占位符 + bind 参数」的组合，
//!   **永远不要**用字符串拼接把用户输入塞进 SQL（那是 SQL 注入）。
//!   过滤条件用「哨兵值」技巧：例如状态不筛选时传 `-1`，
//!   SQL 写成 `(? = -1 OR status = ?)`，这样一条 SQL 就能覆盖「筛选/不筛选」两种情况，
//!   不用在 Rust 里拼字符串。
//! 用到的 API / 关键依赖：`sqlx::query`、`sqlx::Row::try_get`、`sqlx::Transaction`。

use sqlx::any::AnyRow;
use sqlx::Row;

use crate::db::pool::{last_inserted_id, DataSource};
use crate::error::AppError;
use crate::models::common::{like_pattern, now_string};
use crate::models::user::UserQuery;

/// 用户表的一行（内部结构体，不直接给前端）。
#[derive(Debug, Clone)]
pub struct UserRow {
    /// 用户 id。
    pub id: i64,
    /// 登录账号。
    pub username: String,
    /// Argon2id 哈希（PHC 字符串）。
    pub password_hash: String,
    /// 昵称。
    pub nickname: String,
    /// 邮箱。
    pub email: String,
    /// 手机号。
    pub phone: String,
    /// 头像。
    pub avatar: String,
    /// 部门 id。
    pub dept_id: Option<i64>,
    /// 部门名称（联表得到）。
    pub dept_name: Option<String>,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 备注。
    pub remark: String,
    /// 最后登录时间。
    pub last_login_at: Option<String>,
    /// 创建时间。
    pub created_at: Option<String>,
}

impl UserRow {
    /// 把数据库行映射成结构体。
    ///
    /// 做什么：逐列 `try_get`，可空列用 `unwrap_or_default()` 兜底成空串/0。
    /// 为什么可空列要兜底：数据库里 NULL 映射成 Rust 的 `Option<T>`，
    ///   业务上大多想要「空字符串」而不是 `None`，在映射层统一处理后，
    ///   上层服务代码就能少写一堆 `unwrap_or_default()`。
    pub fn from_row(row: &AnyRow) -> Result<Self, AppError> {
        Ok(Self {
            id: row.try_get("id")?,
            username: row.try_get("username")?,
            password_hash: row.try_get("password_hash")?,
            nickname: row
                .try_get::<Option<String>, _>("nickname")?
                .unwrap_or_default(),
            email: row
                .try_get::<Option<String>, _>("email")?
                .unwrap_or_default(),
            phone: row
                .try_get::<Option<String>, _>("phone")?
                .unwrap_or_default(),
            avatar: row
                .try_get::<Option<String>, _>("avatar")?
                .unwrap_or_default(),
            dept_id: row.try_get::<Option<i64>, _>("dept_id")?,
            dept_name: row.try_get::<Option<String>, _>("dept_name")?,
            status: row.try_get("status")?,
            remark: row
                .try_get::<Option<String>, _>("remark")?
                .unwrap_or_default(),
            last_login_at: row.try_get::<Option<String>, _>("last_login_at")?,
            created_at: row.try_get::<Option<String>, _>("created_at")?,
        })
    }
}

/// 用户列表的公共查询片段。
const USER_SELECT: &str =
    "SELECT u.id, u.username, u.password_hash, u.nickname, u.email, u.phone, u.avatar, \
     u.dept_id, u.status, u.remark, u.last_login_at, u.created_at, d.dept_name AS dept_name \
     FROM sys_user u LEFT JOIN sys_dept d ON d.id = u.dept_id";

/// 统计符合条件的用户数量（分页用）。
pub async fn count_users(ds: &DataSource, query: &UserQuery) -> Result<i64, AppError> {
    let sql = ds.sql(
        "SELECT COUNT(*) FROM sys_user u LEFT JOIN sys_dept d ON d.id = u.dept_id \
         WHERE (? = '' OR u.username LIKE ? OR u.nickname LIKE ?) \
           AND (? = -1 OR u.status = ?) \
           AND (? = 0 OR u.dept_id = ?)",
    );
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let status = query.status.unwrap_or(-1);
    let dept_id = query.dept_id.unwrap_or(0);

    let row = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(status)
        .bind(status)
        .bind(dept_id)
        .bind(dept_id)
        .fetch_one(&ds.pool)
        .await?;
    Ok(row.try_get::<i64, _>(0)?)
}

/// 分页查询用户列表。
pub async fn list_users(ds: &DataSource, query: &UserQuery) -> Result<Vec<UserRow>, AppError> {
    let sql = ds.sql(&format!(
        "{USER_SELECT} \
         WHERE (? = '' OR u.username LIKE ? OR u.nickname LIKE ?) \
           AND (? = -1 OR u.status = ?) \
           AND (? = 0 OR u.dept_id = ?) \
         ORDER BY u.id ASC LIMIT ? OFFSET ?"
    ));
    let keyword = query.keyword.clone().unwrap_or_default();
    let pattern = like_pattern(&keyword);
    let status = query.status.unwrap_or(-1);
    let dept_id = query.dept_id.unwrap_or(0);

    let rows = sqlx::query(&sql)
        .bind(keyword)
        .bind(pattern.clone())
        .bind(pattern)
        .bind(status)
        .bind(status)
        .bind(dept_id)
        .bind(dept_id)
        .bind(query.limit())
        .bind(query.offset())
        .fetch_all(&ds.pool)
        .await?;

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(UserRow::from_row(&row)?);
    }
    Ok(result)
}

/// 按 id 查用户。
pub async fn find_user_by_id(ds: &DataSource, id: i64) -> Result<Option<UserRow>, AppError> {
    let sql = ds.sql(&format!("{USER_SELECT} WHERE u.id = ?"));
    let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
    match row {
        Some(row) => Ok(Some(UserRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 按账号查用户（登录时使用）。
pub async fn find_user_by_username(
    ds: &DataSource,
    username: &str,
) -> Result<Option<UserRow>, AppError> {
    let sql = ds.sql(&format!("{USER_SELECT} WHERE u.username = ?"));
    let row = sqlx::query(&sql)
        .bind(username)
        .fetch_optional(&ds.pool)
        .await?;
    match row {
        Some(row) => Ok(Some(UserRow::from_row(&row)?)),
        None => Ok(None),
    }
}

/// 新增用户，返回新用户 id。
///
/// 做什么：插入用户行 → 在**同一事务**里取回自增主键。
/// 为什么用事务：SQLite 的 `last_insert_rowid()` 是连接级的，
///   不固定连接就可能取到别的请求刚插入的 id。
// 参数多是因为「用户表字段多」，这是数据访问层的固有形态，
//   不值得为此把参数打包成结构体（那样反而更难读）。
#[allow(clippy::too_many_arguments)]
pub async fn insert_user(
    ds: &DataSource,
    username: &str,
    password_hash: &str,
    nickname: &str,
    email: &str,
    phone: &str,
    avatar: &str,
    dept_id: Option<i64>,
    status: i64,
    remark: &str,
) -> Result<i64, AppError> {
    let sql = ds.sql(
        "INSERT INTO sys_user (username, password_hash, nickname, email, phone, avatar, dept_id, status, remark, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    );
    let now = now_string();
    let mut tx = ds.pool.begin().await?;
    sqlx::query(&sql)
        .bind(username)
        .bind(password_hash)
        .bind(nickname)
        .bind(email)
        .bind(phone)
        .bind(avatar)
        .bind(dept_id)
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

/// 修改用户资料，返回是否命中。
// 同 insert_user：字段多导致参数多，属于数据访问层的固有形态。
#[allow(clippy::too_many_arguments)]
pub async fn update_user(
    ds: &DataSource,
    id: i64,
    nickname: &str,
    email: &str,
    phone: &str,
    avatar: &str,
    dept_id: Option<i64>,
    status: i64,
    remark: &str,
) -> Result<bool, AppError> {
    let sql = ds.sql(
        "UPDATE sys_user SET nickname = ?, email = ?, phone = ?, avatar = ?, dept_id = ?, status = ?, remark = ?, updated_at = ? WHERE id = ?",
    );
    let result = sqlx::query(&sql)
        .bind(nickname)
        .bind(email)
        .bind(phone)
        .bind(avatar)
        .bind(dept_id)
        .bind(status)
        .bind(remark)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// 重置密码。
pub async fn update_password(
    ds: &DataSource,
    id: i64,
    password_hash: &str,
) -> Result<bool, AppError> {
    let sql = ds.sql("UPDATE sys_user SET password_hash = ?, updated_at = ? WHERE id = ?");
    let result = sqlx::query(&sql)
        .bind(password_hash)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// 删除用户。
pub async fn delete_user(ds: &DataSource, id: i64) -> Result<bool, AppError> {
    let sql = ds.sql("DELETE FROM sys_user WHERE id = ?");
    let result = sqlx::query(&sql).bind(id).execute(&ds.pool).await?;
    Ok(result.rows_affected() > 0)
}

/// 记录最后登录时间。
pub async fn touch_last_login(ds: &DataSource, id: i64) -> Result<(), AppError> {
    let sql = ds.sql("UPDATE sys_user SET last_login_at = ? WHERE id = ?");
    sqlx::query(&sql)
        .bind(now_string())
        .bind(id)
        .execute(&ds.pool)
        .await?;
    Ok(())
}

/// 查询用户已分配的角色。
pub async fn list_roles_of_user(
    ds: &DataSource,
    user_id: i64,
) -> Result<Vec<super::role::RoleRow>, AppError> {
    let sql = ds.sql(
        "SELECT r.id, r.role_code, r.role_name, r.status, r.remark, r.created_at \
         FROM sys_role r INNER JOIN sys_user_role ur ON ur.role_id = r.id \
         WHERE ur.user_id = ? ORDER BY r.id ASC",
    );
    let rows = sqlx::query(&sql).bind(user_id).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(super::role::RoleRow::from_row(&row)?);
    }
    Ok(result)
}

/// 查询用户因角色而拥有的权限码（去重）。
///
/// 做什么：用户 → 角色 → 菜单 → 权限码，三张关联表串起来。
/// 为什么过滤 `m.status = 1`：停用的菜单不应该继续授予权限。
pub async fn list_permissions_of_user(
    ds: &DataSource,
    user_id: i64,
) -> Result<Vec<String>, AppError> {
    let sql = ds.sql(
        "SELECT DISTINCT m.permission FROM sys_menu m \
         INNER JOIN sys_role_menu rm ON rm.menu_id = m.id \
         INNER JOIN sys_user_role ur ON ur.role_id = rm.role_id \
         WHERE ur.user_id = ? AND m.status = 1 AND m.permission IS NOT NULL AND m.permission <> ''",
    );
    let rows = sqlx::query(&sql).bind(user_id).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(row.try_get::<String, _>(0)?);
    }
    Ok(result)
}

/// 查询用户可见的菜单 id 集合（通过角色授权得到）。
pub async fn list_menu_ids_of_user(ds: &DataSource, user_id: i64) -> Result<Vec<i64>, AppError> {
    let sql = ds.sql(
        "SELECT DISTINCT rm.menu_id FROM sys_role_menu rm \
         INNER JOIN sys_user_role ur ON ur.role_id = rm.role_id WHERE ur.user_id = ?",
    );
    let rows = sqlx::query(&sql).bind(user_id).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(row.try_get::<i64, _>(0)?);
    }
    Ok(result)
}

/// 覆盖式设置用户的角色（先删后插，放在一个事务里）。
pub async fn replace_user_roles(
    ds: &DataSource,
    user_id: i64,
    role_ids: &[i64],
) -> Result<(), AppError> {
    let delete_sql = ds.sql("DELETE FROM sys_user_role WHERE user_id = ?");
    let insert_sql = ds.sql("INSERT INTO sys_user_role (user_id, role_id) VALUES (?, ?)");

    let mut tx = ds.pool.begin().await?;
    sqlx::query(&delete_sql)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    for role_id in role_ids {
        sqlx::query(&insert_sql)
            .bind(user_id)
            .bind(*role_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
