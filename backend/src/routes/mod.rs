//! 在架构中的位置：路由层——把「URL + HTTP 方法」映射到处理函数，并统一挂载中间件。
//! 初学者先看这里：Axum 的路由用链式写法注册：
//!   `.route("/api/users", get(users::list).post(users::create))` 表示同一个路径支持两种方法；
//!   路径参数写法是 `/{id}`（**注意不是 `/:id`**，那是 axum 0.7 及以前的写法）。
//!   每个处理器都从 `State` 拿到全局状态、从提取器拿到解析好的入参，
//!   最后统一包成 `{code, message, data}` 返回。
//! 用到的 API / 关键依赖：`axum::Router`、`axum::routing::{get, post, put, delete}`、
//!   `axum::extract::{State, Json}`、`axum::middleware`。

pub mod auth;
pub mod configs;
pub mod dashboard;
pub mod depts;
pub mod dicts;
pub mod health;
pub mod menus;
pub mod operation_logs;
pub mod roles;
pub mod screen;
pub mod users;

use axum::routing::{get, post, put};
use axum::Router;

use crate::middleware::cors::cors_layer;
use crate::middleware::operation_log::operation_log;
use crate::middleware::request_log::request_log;
use crate::state::AppState;

/// 组装完整路由表。
///
/// 做什么：注册所有 `/api` 路由，并按「CORS → 请求日志 → 操作日志」的顺序套上中间件。
/// 为什么中间件顺序要讲究：CORS 放最外层，这样连错误响应（401/403/500）也会带上跨域头，
///   否则前端会看到「网络错误」而不是真正的错误信息。
pub fn router(state: AppState) -> Router {
    Router::new()
        // ---- 健康检查（公开）----
        .route("/api/health", get(health::health))
        // ---- 认证 ----
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/profile", get(auth::profile))
        // ---- 菜单与路由 ----
        .route("/api/menus/routes", get(menus::routes))
        .route("/api/menus/tree", get(menus::tree))
        .route("/api/menus", get(menus::list).post(menus::create))
        .route("/api/menus/{id}", put(menus::update).delete(menus::delete))
        // ---- 用户 ----
        .route("/api/users", get(users::list).post(users::create))
        .route(
            "/api/users/{id}",
            get(users::detail).put(users::update).delete(users::delete),
        )
        .route("/api/users/{id}/password", put(users::reset_password))
        .route("/api/users/{id}/roles", put(users::assign_roles))
        // ---- 角色 ----
        .route("/api/roles", get(roles::list).post(roles::create))
        .route("/api/roles/{id}", put(roles::update).delete(roles::delete))
        .route(
            "/api/roles/{id}/menus",
            get(roles::menus).put(roles::assign_menus),
        )
        // ---- 字典 ----
        .route(
            "/api/dict-types",
            get(dicts::list_types).post(dicts::create_type),
        )
        .route(
            "/api/dict-types/{id}",
            put(dicts::update_type).delete(dicts::delete_type),
        )
        .route(
            "/api/dict-items",
            get(dicts::list_items).post(dicts::create_item),
        )
        .route(
            "/api/dict-items/{id}",
            put(dicts::update_item).delete(dicts::delete_item),
        )
        .route("/api/dicts/{dict_type}/items", get(dicts::items_by_type))
        // ---- 参数配置 ----
        .route("/api/configs", get(configs::list).post(configs::create))
        .route(
            "/api/configs/{id}",
            put(configs::update).delete(configs::delete),
        )
        // ---- 仪表盘 ----
        .route("/api/dashboard/summary", get(dashboard::summary))
        // ---- 监控大屏 ----
        .route("/api/screen/overview", get(screen::overview))
        // ---- 部门（用户表单里的部门下拉框用；扁平列表，前端自己拼树）----
        .route("/api/depts", get(depts::list))
        // ---- 操作日志 ----
        .route("/api/operation-logs", get(operation_logs::list))
        // ---- 中间件（后加的在外层）----
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            operation_log,
        ))
        .layer(axum::middleware::from_fn(request_log))
        .layer(cors_layer(&state.config.cors_origins))
        .with_state(state)
}
