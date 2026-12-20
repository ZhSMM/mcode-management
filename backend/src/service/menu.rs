//! 在架构中的位置：菜单业务逻辑，**尤其是「后端菜单表 → 前端动态路由树」的翻译器**。
//! 初学者先看这里：前端登录后会调用 `GET /api/menus/routes` 拿到一棵路由树，
//!   然后用 `router.addRoute` 把它注册进 Vue Router，动态菜单就是这么来的。
//!   本文件里的 `build_route_tree` 是一个**纯函数**（只依赖入参、不查数据库），
//!   所以可以脱离数据库做单元测试——这是本项目最重要的单元测试之一。
//! 用到的 API / 关键依赖：`std::collections::HashMap`（建树）、`serde`（DTO）。

use std::collections::{HashMap, HashSet};

use crate::auth::guard::{allowed_menu_ids, CurrentUser};
use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::menu::{
    CreateMenuRequest, MenuDto, MenuQuery, MenuTreeNode, RouteMeta, RouteNode, UpdateMenuRequest,
};
use crate::repository;
use crate::repository::menu::MenuRow;

/// 把路径片段转成 PascalCase 路由名。
///
/// 做什么：`"system"` → `"System"`，`"user-list"` → `"UserList"`。
/// 为什么这样转：Vue Router 要求路由 `name` 唯一且用 PascalCase 风格，
///   便于在代码里 `router.push({ name: "SystemUser" })`。
fn pascal_case(input: &str) -> String {
    let mut output = String::new();
    for word in input.split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            output.extend(first.to_uppercase());
            output.push_str(chars.as_str());
        }
    }
    output
}

/// 从路由路径里取出最后一段（`/system/user` → `user`）。
fn path_segment(path: &str) -> String {
    let cleaned = path.trim_matches('/');
    cleaned
        .rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or("")
        .to_string()
}

/// 生成一个在全局唯一的路由名（重复时追加数字后缀）。
fn unique_name(base: String, used: &mut HashSet<String>) -> String {
    if used.insert(base.clone()) {
        return base;
    }
    let mut index = 2;
    loop {
        let candidate = format!("{base}{index}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        index += 1;
    }
}

/// 递归构建路由节点的子节点。
fn build_children(
    children_map: &HashMap<i64, Vec<&MenuRow>>,
    parent_id: i64,
    name_prefix: &str,
    used_names: &mut HashSet<String>,
) -> Vec<RouteNode> {
    let mut menus = children_map.get(&parent_id).cloned().unwrap_or_default();
    // 同级按 sort_order 升序；sort_order 相同再按 id 升序，保证顺序稳定。
    menus.sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then(a.id.cmp(&b.id)));

    let mut nodes = Vec::with_capacity(menus.len());
    for menu in menus {
        let segment = path_segment(menu.path.as_deref().unwrap_or_default());
        let base_name = format!("{name_prefix}{}", pascal_case(&segment));
        let name = unique_name(base_name, used_names);

        let node = RouteNode {
            name: name.clone(),
            path: menu.path.clone().unwrap_or_default(),
            component: menu
                .component
                .clone()
                .unwrap_or_else(|| "Layout".to_string()),
            redirect: menu.redirect.clone(),
            meta: RouteMeta {
                title: menu.menu_name.clone(),
                icon: menu.icon.clone().unwrap_or_default(),
                permission: menu.permission.clone().unwrap_or_default(),
                hidden: menu.visible == 0,
                keep_alive: menu.keep_alive == 1,
                always_show: menu.always_show == 1,
                order: menu.sort_order,
            },
            children: build_children(children_map, menu.id, &name, used_names),
        };
        nodes.push(node);
    }
    nodes
}

/// 把菜单列表翻译成前端路由树（**纯函数**，可单元测试）。
///
/// 做什么：
///   1) 只保留「目录 M / 菜单 C」两类，按钮 F 不进路由树；
///   2) 只保留启用状态（status = 1）的菜单；
///   3) `allowed` 为 `Some` 时只保留该用户有权访问的菜单（`None` 表示全部可见，例如管理员）；
///   4) 按父子关系建树，同级按 `sort_order` 升序；
///   5) 生成唯一的 PascalCase 路由名。
/// 为什么按钮不进路由树：按钮没有页面，只有权限码，它要出现在用户的 `permissions` 里，
///   而不是出现在路由里。
pub fn build_route_tree(menus: &[MenuRow], allowed: Option<&HashSet<i64>>) -> Vec<RouteNode> {
    let visible: Vec<&MenuRow> = menus
        .iter()
        .filter(|menu| menu.menu_type == "M" || menu.menu_type == "C")
        .filter(|menu| menu.status == 1)
        .filter(|menu| match allowed {
            Some(ids) => ids.contains(&menu.id),
            None => true,
        })
        .collect();

    // 先按 parent_id 分组，再从根节点（parent_id = 0）递归展开。
    let mut children_map: HashMap<i64, Vec<&MenuRow>> = HashMap::new();
    for menu in &visible {
        children_map.entry(menu.parent_id).or_default().push(menu);
    }

    let mut used_names: HashSet<String> = HashSet::new();
    build_children(&children_map, 0, "", &mut used_names)
}

/// 把菜单行转换成扁平 DTO。
fn to_dto(row: &MenuRow) -> MenuDto {
    MenuDto {
        id: row.id,
        parent_id: row.parent_id,
        menu_name: row.menu_name.clone(),
        menu_type: row.menu_type.clone(),
        path: row.path.clone(),
        component: row.component.clone(),
        redirect: row.redirect.clone(),
        icon: row.icon.clone(),
        permission: row.permission.clone(),
        sort_order: row.sort_order,
        visible: row.visible,
        keep_alive: row.keep_alive,
        always_show: row.always_show,
        status: row.status,
        created_at: row.created_at.clone(),
    }
}

/// 查询菜单列表（扁平）。
pub async fn list_menus(ds: &DataSource, query: &MenuQuery) -> Result<Vec<MenuDto>, AppError> {
    let rows = repository::menu::list_menus(ds, query).await?;
    Ok(rows.iter().map(to_dto).collect())
}

/// 查询菜单树（供角色分配勾选）。
pub async fn menu_tree(ds: &DataSource) -> Result<Vec<MenuTreeNode>, AppError> {
    let rows = repository::menu::list_all_menus(ds).await?;
    Ok(build_menu_tree(&rows))
}

/// 把菜单行列表组装成树（**纯函数**）。
///
/// 做什么：按 parent_id 建树，顶级菜单的 parent_id 是 0。
/// 为什么菜单树要包含按钮（F）：角色分配页要能勾选按钮权限，
///   否则就没法给角色授权「新增/修改/删除」这类操作。
pub fn build_menu_tree(menus: &[MenuRow]) -> Vec<MenuTreeNode> {
    let mut children_map: HashMap<i64, Vec<&MenuRow>> = HashMap::new();
    for menu in menus {
        children_map.entry(menu.parent_id).or_default().push(menu);
    }
    fn build(children_map: &HashMap<i64, Vec<&MenuRow>>, parent_id: i64) -> Vec<MenuTreeNode> {
        let mut items = children_map.get(&parent_id).cloned().unwrap_or_default();
        items.sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then(a.id.cmp(&b.id)));
        items
            .into_iter()
            .map(|menu| MenuTreeNode {
                id: menu.id,
                parent_id: menu.parent_id,
                menu_name: menu.menu_name.clone(),
                menu_type: menu.menu_type.clone(),
                path: menu.path.clone(),
                component: menu.component.clone(),
                permission: menu.permission.clone(),
                sort_order: menu.sort_order,
                status: menu.status,
                children: build(children_map, menu.id),
            })
            .collect()
    }
    build(&children_map, 0)
}

/// 生成当前用户的动态路由树。
///
/// 做什么：查菜单 → 算用户可见菜单集合 → 调用纯函数建树。
/// 为什么管理员走 `None`（全部可见）：管理员在界面上新增菜单后应当立刻能看到，
///   不需要再去角色里勾一次。
pub async fn user_route_tree(
    ds: &DataSource,
    current: &CurrentUser,
) -> Result<Vec<RouteNode>, AppError> {
    let menus = repository::menu::list_enabled_menus(ds).await?;
    if current.is_admin() {
        Ok(build_route_tree(&menus, None))
    } else {
        let ids = allowed_menu_ids(ds, current).await?;
        Ok(build_route_tree(&menus, Some(&ids)))
    }
}

/// 新增菜单。
pub async fn create_menu(ds: &DataSource, request: &CreateMenuRequest) -> Result<i64, AppError> {
    let menu_type = request.menu_type.trim().to_uppercase();
    if !["M", "C", "F"].contains(&menu_type.as_str()) {
        return Err(AppError::BadRequest("菜单类型只能是 M / C / F".to_string()));
    }
    if request.menu_name.trim().is_empty() {
        return Err(AppError::BadRequest("菜单名称不能为空".to_string()));
    }
    // 按钮必须配置权限码，否则它没有任何意义。
    if menu_type == "F" && request.permission.as_deref().unwrap_or_default().is_empty() {
        return Err(AppError::BadRequest("按钮类型必须填写权限码".to_string()));
    }

    repository::menu::insert_menu(
        ds,
        request.parent_id.unwrap_or(0),
        request.menu_name.trim(),
        &menu_type,
        request.path.as_deref(),
        request.component.as_deref(),
        request.redirect.as_deref(),
        request.icon.as_deref(),
        request.permission.as_deref(),
        request.sort_order.unwrap_or(0),
        request.visible.unwrap_or(1),
        request.keep_alive.unwrap_or(1),
        request.always_show.unwrap_or(0),
        request.status.unwrap_or(1),
    )
    .await
}

/// 修改菜单。
pub async fn update_menu(
    ds: &DataSource,
    id: i64,
    request: &UpdateMenuRequest,
) -> Result<(), AppError> {
    let current = repository::menu::find_menu_by_id(ds, id)
        .await?
        .ok_or_else(|| AppError::NotFound("菜单不存在".to_string()))?;

    let menu_type = request
        .menu_type
        .as_deref()
        .map(|t| t.trim().to_uppercase())
        .unwrap_or_else(|| current.menu_type.clone());
    if !["M", "C", "F"].contains(&menu_type.as_str()) {
        return Err(AppError::BadRequest("菜单类型只能是 M / C / F".to_string()));
    }

    let parent_id = request.parent_id.unwrap_or(current.parent_id);
    if parent_id == id {
        return Err(AppError::BadRequest("父菜单不能是自己".to_string()));
    }

    repository::menu::update_menu(
        ds,
        id,
        parent_id,
        request.menu_name.as_deref().unwrap_or(&current.menu_name),
        &menu_type,
        request.path.as_deref().or(current.path.as_deref()),
        request
            .component
            .as_deref()
            .or(current.component.as_deref()),
        request.redirect.as_deref().or(current.redirect.as_deref()),
        request.icon.as_deref().or(current.icon.as_deref()),
        request
            .permission
            .as_deref()
            .or(current.permission.as_deref()),
        request.sort_order.unwrap_or(current.sort_order),
        request.visible.unwrap_or(current.visible),
        request.keep_alive.unwrap_or(current.keep_alive),
        request.always_show.unwrap_or(current.always_show),
        request.status.unwrap_or(current.status),
    )
    .await?;
    Ok(())
}

/// 删除菜单（有子节点时拒绝）。
pub async fn delete_menu(ds: &DataSource, id: i64) -> Result<(), AppError> {
    if repository::menu::count_children(ds, id).await? > 0 {
        return Err(AppError::BadRequest(
            "该菜单下还有子菜单，无法删除".to_string(),
        ));
    }
    let deleted = repository::menu::delete_menu(ds, id).await?;
    if !deleted {
        return Err(AppError::NotFound("菜单不存在".to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一条测试用的菜单行。
    ///
    /// 参数多是因为菜单表的字段本身就多，用一个结构体字面量反而更容易写错顺序，
    /// 所以这里保留位置参数并显式豁免 clippy 的参数数量检查（仅测试代码使用）。
    #[allow(clippy::too_many_arguments)]
    fn menu(
        id: i64,
        parent_id: i64,
        name: &str,
        menu_type: &str,
        path: &str,
        component: &str,
        permission: Option<&str>,
        sort_order: i64,
    ) -> MenuRow {
        MenuRow {
            id,
            parent_id,
            menu_name: name.to_string(),
            menu_type: menu_type.to_string(),
            path: Some(path.to_string()),
            component: Some(component.to_string()),
            redirect: None,
            icon: Some("User".to_string()),
            permission: permission.map(|p| p.to_string()),
            sort_order,
            visible: 1,
            keep_alive: 1,
            always_show: 0,
            status: 1,
            created_at: None,
        }
    }

    #[test]
    fn 路由树过滤按钮并按父子建树() {
        let menus = vec![
            menu(
                1,
                0,
                "首页",
                "C",
                "/dashboard",
                "views/dashboard/index",
                Some("dashboard:view"),
                1,
            ),
            menu(2, 0, "系统管理", "M", "/system", "Layout", None, 2),
            menu(
                3,
                2,
                "用户管理",
                "C",
                "user",
                "views/system/user/index",
                Some("system:user:list"),
                1,
            ),
            menu(
                20,
                3,
                "用户新增",
                "F",
                "",
                "",
                Some("system:user:create"),
                1,
            ),
        ];

        let tree = build_route_tree(&menus, None);
        // 按钮不进路由树
        assert_eq!(tree.len(), 2);
        let system = tree
            .iter()
            .find(|node| node.path == "/system")
            .expect("系统管理目录应存在");
        assert_eq!(system.name, "System");
        assert_eq!(system.component, "Layout");
        assert_eq!(system.children.len(), 1);
        assert_eq!(system.children[0].name, "SystemUser");
        assert_eq!(system.children[0].path, "user");
        assert_eq!(system.children[0].component, "views/system/user/index");
        assert_eq!(system.children[0].meta.permission, "system:user:list");
        assert!(system.children[0].children.is_empty());
    }

    #[test]
    fn 路由树按权限集合过滤() {
        let menus = vec![
            menu(
                1,
                0,
                "首页",
                "C",
                "/dashboard",
                "views/dashboard/index",
                Some("dashboard:view"),
                1,
            ),
            menu(2, 0, "系统管理", "M", "/system", "Layout", None, 2),
            menu(
                3,
                2,
                "用户管理",
                "C",
                "user",
                "views/system/user/index",
                Some("system:user:list"),
                1,
            ),
            menu(
                4,
                2,
                "角色管理",
                "C",
                "role",
                "views/system/role/index",
                Some("system:role:list"),
                2,
            ),
        ];
        let allowed: HashSet<i64> = [1, 2, 3].into_iter().collect();
        let tree = build_route_tree(&menus, Some(&allowed));
        assert_eq!(tree.len(), 2);
        let system = tree.iter().find(|n| n.path == "/system").unwrap();
        assert_eq!(system.children.len(), 1);
        assert_eq!(system.children[0].path, "user");
    }

    #[test]
    fn 路由树忽略停用菜单并按排序号排序() {
        let mut disabled = menu(5, 0, "已停用", "C", "/disabled", "views/x/index", None, 3);
        disabled.status = 0;
        let menus = vec![
            menu(4, 0, "第二", "C", "/second", "views/x/index", None, 2),
            menu(3, 0, "第一", "C", "/first", "views/x/index", None, 1),
            disabled,
        ];
        let tree = build_route_tree(&menus, None);
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].path, "/first");
        assert_eq!(tree[1].path, "/second");
    }

    #[test]
    fn 路由名唯一() {
        let menus = vec![
            menu(1, 0, "A", "C", "/same", "views/x/index", None, 1),
            menu(2, 0, "B", "C", "/same", "views/y/index", None, 2),
        ];
        let tree = build_route_tree(&menus, None);
        assert_ne!(tree[0].name, tree[1].name);
    }

    #[test]
    fn 菜单树包含按钮() {
        let menus = vec![
            menu(2, 0, "系统管理", "M", "/system", "Layout", None, 2),
            menu(
                3,
                2,
                "用户管理",
                "C",
                "user",
                "views/system/user/index",
                Some("system:user:list"),
                1,
            ),
            menu(
                20,
                3,
                "用户新增",
                "F",
                "",
                "",
                Some("system:user:create"),
                1,
            ),
        ];
        let tree = build_menu_tree(&menus);
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].children.len(), 1);
        assert_eq!(tree[0].children[0].children.len(), 1);
        assert_eq!(tree[0].children[0].children[0].menu_type, "F");
    }
}
