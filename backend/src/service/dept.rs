//! 在架构中的位置：部门业务逻辑。
//! 初学者先看这里：部门只有一个「查询列表」的诉求（用户表单要选部门），
//!   所以这一层很薄——把数据库行转成 DTO 就返回。
//! 用到的 API / 关键依赖：`repository`（数据访问）、`models::dept`（DTO）。

use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::dept::DeptDto;
use crate::repository;

/// 部门行 → DTO。
fn to_dto(row: &repository::dept::DeptRow) -> DeptDto {
    DeptDto {
        id: row.id,
        parent_id: row.parent_id,
        dept_name: row.dept_name.clone(),
        dept_code: row.dept_code.clone(),
        sort_order: row.sort_order,
        status: row.status,
        created_at: row.created_at.clone(),
    }
}

/// 查询全部部门（**扁平列表**，前端自己按 `parentId` 拼成树）。
///
/// 为什么返回扁平列表而不是树：
///   扁平列表对前端更友好——组件内部可以自由决定怎么展示（树形选择器 / 平铺下拉），
///   而后端返回树结构时前端想改层级还得先拆平。
pub async fn list_depts(ds: &DataSource) -> Result<Vec<DeptDto>, AppError> {
    let rows = repository::dept::list_depts(ds).await?;
    Ok(rows.iter().map(to_dto).collect())
}
