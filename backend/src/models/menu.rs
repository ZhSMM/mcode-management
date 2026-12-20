//! 在架构中的位置：菜单模块的请求/响应模型，含**前端动态路由**的结构定义。
//! 初学者先看这里：后端把 `sys_menu` 表翻译成前端 Vue Router 能直接消费的路由树。
//!   三种菜单类型：
//!   - `M` 目录：component 固定 `Layout`，path 以 `/` 开头，充当一级菜单；
//!   - `C` 菜单：component 是 `views/xxx/index`，对应前端的页面；
//!   - `F` 按钮：不出现在路由树里，但它的 `permission` 会进入用户的权限码集合。
//! 用到的 API / 关键依赖：`serde`。

use serde::{Deserialize, Serialize};

/// 菜单列表查询条件：`?keyword=&status=`。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MenuQuery {
    /// 关键字：匹配菜单名称或权限码。
    #[serde(default)]
    pub keyword: Option<String>,
    /// 状态过滤。
    #[serde(default)]
    pub status: Option<i64>,
    /// 菜单类型过滤（M / C / F）。
    #[serde(default)]
    pub menu_type: Option<String>,
}

/// 菜单详情响应体（扁平列表用）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuDto {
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
    /// 前端组件路径。
    pub component: Option<String>,
    /// 重定向地址。
    pub redirect: Option<String>,
    /// Element Plus 图标组件名。
    pub icon: Option<String>,
    /// 权限码，例如 `system:user:create`。
    pub permission: Option<String>,
    /// 同级排序号。
    pub sort_order: i64,
    /// 是否显示在侧边栏：1=显示 0=隐藏（路由仍然注册）。
    pub visible: i64,
    /// 是否缓存组件：1=缓存 0=不缓存。
    pub keep_alive: i64,
    /// 是否总是显示父级：1=是 0=自动折叠。
    pub always_show: i64,
    /// 状态：1=启用 0=停用。
    pub status: i64,
    /// 创建时间。
    pub created_at: Option<String>,
}

/// 菜单树节点（角色分配勾选用，含按钮）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuTreeNode {
    /// 菜单 id。
    pub id: i64,
    /// 父菜单 id。
    pub parent_id: i64,
    /// 菜单名称（前端 el-tree 的 label）。
    pub menu_name: String,
    /// 菜单类型。
    pub menu_type: String,
    /// 路由地址。
    pub path: Option<String>,
    /// 组件路径。
    pub component: Option<String>,
    /// 权限码。
    pub permission: Option<String>,
    /// 排序号。
    pub sort_order: i64,
    /// 状态。
    pub status: i64,
    /// 子菜单。
    pub children: Vec<MenuTreeNode>,
}

/// 新增菜单请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMenuRequest {
    /// 父菜单 id，0 表示顶级。
    #[serde(default)]
    pub parent_id: Option<i64>,
    /// 菜单名称（必填）。
    pub menu_name: String,
    /// 菜单类型：M / C / F（必填）。
    pub menu_type: String,
    /// 路由地址。
    #[serde(default)]
    pub path: Option<String>,
    /// 组件路径。
    #[serde(default)]
    pub component: Option<String>,
    /// 重定向地址。
    #[serde(default)]
    pub redirect: Option<String>,
    /// 图标名。
    #[serde(default)]
    pub icon: Option<String>,
    /// 权限码。
    #[serde(default)]
    pub permission: Option<String>,
    /// 排序号。
    #[serde(default)]
    pub sort_order: Option<i64>,
    /// 是否显示。
    #[serde(default)]
    pub visible: Option<i64>,
    /// 是否缓存。
    #[serde(default)]
    pub keep_alive: Option<i64>,
    /// 是否总是显示父级。
    #[serde(default)]
    pub always_show: Option<i64>,
    /// 状态。
    #[serde(default)]
    pub status: Option<i64>,
}

/// 修改菜单请求体。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMenuRequest {
    /// 父菜单 id。
    #[serde(default)]
    pub parent_id: Option<i64>,
    /// 菜单名称。
    #[serde(default)]
    pub menu_name: Option<String>,
    /// 菜单类型。
    #[serde(default)]
    pub menu_type: Option<String>,
    /// 路由地址。
    #[serde(default)]
    pub path: Option<String>,
    /// 组件路径。
    #[serde(default)]
    pub component: Option<String>,
    /// 重定向地址。
    #[serde(default)]
    pub redirect: Option<String>,
    /// 图标名。
    #[serde(default)]
    pub icon: Option<String>,
    /// 权限码。
    #[serde(default)]
    pub permission: Option<String>,
    /// 排序号。
    #[serde(default)]
    pub sort_order: Option<i64>,
    /// 是否显示。
    #[serde(default)]
    pub visible: Option<i64>,
    /// 是否缓存。
    #[serde(default)]
    pub keep_alive: Option<i64>,
    /// 是否总是显示父级。
    #[serde(default)]
    pub always_show: Option<i64>,
    /// 状态。
    #[serde(default)]
    pub status: Option<i64>,
}

/// 前端动态路由节点（`GET /api/menus/routes` 的元素）。
#[derive(Debug, Clone, Serialize)]
pub struct RouteNode {
    /// 唯一路由名（PascalCase），前端 `router.addRoute` 需要它唯一。
    pub name: String,
    /// 路由地址：目录以 `/` 开头，子菜单用相对路径。
    pub path: String,
    /// 组件路径：目录是 `Layout`，菜单是 `views/xxx/index`。
    pub component: String,
    /// 重定向地址（可为 null）。
    pub redirect: Option<String>,
    /// 路由元信息。
    pub meta: RouteMeta,
    /// 子路由。
    pub children: Vec<RouteNode>,
}

/// 路由元信息（前端侧边栏显示什么、要不要缓存，都在这里）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteMeta {
    /// 菜单标题。
    pub title: String,
    /// Element Plus 图标名。
    pub icon: String,
    /// 权限码（没有则空字符串）。
    pub permission: String,
    /// 是否在侧边栏隐藏。
    pub hidden: bool,
    /// 是否缓存组件。
    pub keep_alive: bool,
    /// 是否总是显示父级。
    pub always_show: bool,
    /// 同级排序号。
    pub order: i64,
}
