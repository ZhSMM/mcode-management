//! 在架构中的位置：参数配置业务逻辑。
//! 初学者先看这里：参数配置就是「键值对」管理，套路与其他模块一致。
//! 用到的 API / 关键依赖：`repository`（数据访问）。

use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::config::{ConfigDto, ConfigQuery, CreateConfigRequest, UpdateConfigRequest};
use crate::repository;
use crate::response::PageResult;

/// 参数行 → DTO。
fn to_dto(row: &repository::config::ConfigRow) -> ConfigDto {
    ConfigDto {
        id: row.id,
        config_key: row.config_key.clone(),
        config_value: row.config_value.clone(),
        config_name: row.config_name.clone(),
        remark: row.remark.clone(),
        created_at: row.created_at.clone(),
    }
}

/// 分页查询参数列表。
pub async fn list_configs(
    ds: &DataSource,
    query: &ConfigQuery,
) -> Result<PageResult<ConfigDto>, AppError> {
    let total = repository::config::count_configs(ds, query).await?;
    let rows = repository::config::list_configs(ds, query).await?;
    let list = rows.iter().map(to_dto).collect();
    Ok(PageResult::new(list, total, query.page, query.page_size))
}

/// 新增参数。
pub async fn create_config(
    ds: &DataSource,
    request: &CreateConfigRequest,
) -> Result<i64, AppError> {
    let key = request.config_key.trim();
    if key.is_empty() {
        return Err(AppError::BadRequest("参数名不能为空".to_string()));
    }
    if repository::config::find_config_by_key(ds, key)
        .await?
        .is_some()
    {
        return Err(AppError::BadRequest("参数名已存在".to_string()));
    }
    repository::config::insert_config(
        ds,
        key,
        request.config_value.as_deref(),
        request.config_name.as_deref(),
        request.remark.as_deref().unwrap_or_default(),
    )
    .await
}

/// 修改参数。
pub async fn update_config(
    ds: &DataSource,
    id: i64,
    request: &UpdateConfigRequest,
) -> Result<(), AppError> {
    let current = repository::config::find_config_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("参数不存在".to_string()))?;

    repository::config::update_config(
        ds,
        id,
        request
            .config_value
            .as_deref()
            .or(current.config_value.as_deref()),
        request
            .config_name
            .as_deref()
            .or(current.config_name.as_deref()),
        request.remark.as_deref().unwrap_or(&current.remark),
    )
    .await?;
    Ok(())
}

/// 删除参数。
pub async fn delete_config(ds: &DataSource, id: i64) -> Result<(), AppError> {
    let deleted = repository::config::delete_config(ds, id).await?;
    if !deleted {
        return Err(AppError::NotFound("参数不存在".to_string()));
    }
    Ok(())
}
