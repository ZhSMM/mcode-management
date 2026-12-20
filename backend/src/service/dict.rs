//! 在架构中的位置：字典管理业务逻辑（字典类型 + 字典项）。
//! 初学者先看这里：字典模块有两组接口，但业务规则完全一致，这里放在一起。
//! 用到的 API / 关键依赖：`repository`（数据访问）。

use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::dict::{
    CreateDictItemRequest, CreateDictTypeRequest, DictItemDto, DictItemQuery, DictTypeDto,
    DictTypeQuery, UpdateDictItemRequest, UpdateDictTypeRequest,
};
use crate::repository;
use crate::response::PageResult;

/// 字典类型行 → DTO。
fn type_to_dto(row: &repository::dict::DictTypeRow) -> DictTypeDto {
    DictTypeDto {
        id: row.id,
        dict_name: row.dict_name.clone(),
        dict_type: row.dict_type.clone(),
        status: row.status,
        remark: row.remark.clone(),
        created_at: row.created_at.clone(),
    }
}

/// 字典项行 → DTO。
fn item_to_dto(row: &repository::dict::DictItemRow) -> DictItemDto {
    DictItemDto {
        id: row.id,
        dict_type: row.dict_type.clone(),
        label: row.label.clone(),
        value: row.value.clone(),
        sort_order: row.sort_order,
        status: row.status,
        remark: row.remark.clone(),
        created_at: row.created_at.clone(),
    }
}

/// 分页查询字典类型。
pub async fn list_dict_types(
    ds: &DataSource,
    query: &DictTypeQuery,
) -> Result<PageResult<DictTypeDto>, AppError> {
    let total = repository::dict::count_dict_types(ds, query).await?;
    let rows = repository::dict::list_dict_types(ds, query).await?;
    let list = rows.iter().map(type_to_dto).collect();
    Ok(PageResult::new(list, total, query.page, query.page_size))
}

/// 分页查询字典项。
pub async fn list_dict_items(
    ds: &DataSource,
    query: &DictItemQuery,
) -> Result<PageResult<DictItemDto>, AppError> {
    let total = repository::dict::count_dict_items(ds, query).await?;
    let rows = repository::dict::list_dict_items(ds, query).await?;
    let list = rows.iter().map(item_to_dto).collect();
    Ok(PageResult::new(list, total, query.page, query.page_size))
}

/// 按类型取启用中的字典项（前端下拉框用，只需登录）。
pub async fn list_enabled_items(
    ds: &DataSource,
    dict_type: &str,
) -> Result<Vec<DictItemDto>, AppError> {
    let rows = repository::dict::list_enabled_items_by_type(ds, dict_type).await?;
    Ok(rows.iter().map(item_to_dto).collect())
}

/// 新增字典类型。
pub async fn create_dict_type(
    ds: &DataSource,
    request: &CreateDictTypeRequest,
) -> Result<i64, AppError> {
    let dict_type = request.dict_type.trim();
    if dict_type.is_empty() || request.dict_name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "字典名称和字典类型不能为空".to_string(),
        ));
    }
    if repository::dict::find_dict_type_by_code(ds, dict_type)
        .await?
        .is_some()
    {
        return Err(AppError::BadRequest("字典类型已存在".to_string()));
    }
    repository::dict::insert_dict_type(
        ds,
        request.dict_name.trim(),
        dict_type,
        request.status.unwrap_or(1),
        request.remark.as_deref().unwrap_or_default(),
    )
    .await
}

/// 修改字典类型。
pub async fn update_dict_type(
    ds: &DataSource,
    id: i64,
    request: &UpdateDictTypeRequest,
) -> Result<(), AppError> {
    let current = repository::dict::find_dict_type_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("字典类型不存在".to_string()))?;

    repository::dict::update_dict_type(
        ds,
        id,
        request.dict_name.as_deref().unwrap_or(&current.dict_name),
        request.status.unwrap_or(current.status),
        request.remark.as_deref().unwrap_or(&current.remark),
    )
    .await?;
    Ok(())
}

/// 删除字典类型。
pub async fn delete_dict_type(ds: &DataSource, id: i64) -> Result<(), AppError> {
    let deleted = repository::dict::delete_dict_type(ds, id).await?;
    if !deleted {
        return Err(AppError::NotFound("字典类型不存在".to_string()));
    }
    Ok(())
}

/// 新增字典项。
pub async fn create_dict_item(
    ds: &DataSource,
    request: &CreateDictItemRequest,
) -> Result<i64, AppError> {
    if request.dict_type.trim().is_empty()
        || request.label.trim().is_empty()
        || request.value.trim().is_empty()
    {
        return Err(AppError::BadRequest(
            "字典类型、显示文本和存储值都不能为空".to_string(),
        ));
    }
    if repository::dict::find_dict_type_by_code(ds, request.dict_type.trim())
        .await?
        .is_none()
    {
        return Err(AppError::BadRequest("字典类型不存在".to_string()));
    }
    repository::dict::insert_dict_item(
        ds,
        request.dict_type.trim(),
        request.label.trim(),
        request.value.trim(),
        request.sort_order.unwrap_or(0),
        request.status.unwrap_or(1),
        request.remark.as_deref().unwrap_or_default(),
    )
    .await
}

/// 修改字典项。
pub async fn update_dict_item(
    ds: &DataSource,
    id: i64,
    request: &UpdateDictItemRequest,
) -> Result<(), AppError> {
    let current = repository::dict::find_dict_item_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("字典项不存在".to_string()))?;

    repository::dict::update_dict_item(
        ds,
        id,
        request.label.as_deref().unwrap_or(&current.label),
        request.value.as_deref().unwrap_or(&current.value),
        request.sort_order.unwrap_or(current.sort_order),
        request.status.unwrap_or(current.status),
        request.remark.as_deref().unwrap_or(&current.remark),
    )
    .await?;
    Ok(())
}

/// 删除字典项。
pub async fn delete_dict_item(ds: &DataSource, id: i64) -> Result<(), AppError> {
    let deleted = repository::dict::delete_dict_item(ds, id).await?;
    if !deleted {
        return Err(AppError::NotFound("字典项不存在".to_string()));
    }
    Ok(())
}
