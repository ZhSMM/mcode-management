//! 在架构中的位置：**集成测试**。它把整个后端「组装起来」并像真实客户端一样发请求。
//! 初学者先看这里：集成测试与单元测试的区别——
//!   单元测试：只测一个纯函数，不启动数据库（快、覆盖逻辑细节）；
//!   集成测试：启动真实的连接池 + 真实的迁移 + 真实的 HTTP 路由（慢、但能验证「整体能不能跑通」）。
//!   本文件覆盖了契约第 12 节要求的后端验收场景：
//!   登录 → 拿 token → 取动态菜单 → 用户增删改查 → 无 token 401 → 权限不足 403。
//! 用到的 API / 关键依赖：`tower::ServiceExt::oneshot`（在进程内直接调用路由，不用真的监听端口）、
//!   `http_body_util::BodyExt`（读取响应体）、`serde_json`（断言 JSON 结构）。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use management_backend::config::AppConfig;
use management_backend::db::pool::{DataSourceConfig, DbKind};
use management_backend::state::AppState;
use management_backend::{bootstrap, build_app};
use serde_json::{json, Value};
use sqlx::Row;
use tower::ServiceExt;

/// 每次测试用一个独立的临时目录存 SQLite 文件，互不干扰。
fn unique_test_dir() -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("系统时间早于 1970")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "mgmt-api-test-{}-{}-{}",
        std::process::id(),
        stamp,
        counter
    ));
    std::fs::create_dir_all(&dir).expect("创建临时目录失败");
    dir
}

/// 构造测试用的应用配置。
fn test_config() -> AppConfig {
    AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        cors_origins: vec!["http://localhost:5173".to_string()],
        jwt_secret: "integration-test-secret".to_string(),
        jwt_expires_in: 7200,
        env: "test".to_string(),
        datasources_file: PathBuf::new(),
    }
}

/// 构造两个 SQLite 数据源（primary / analytics），路径指向临时目录。
fn test_datasources(dir: &Path) -> Vec<DataSourceConfig> {
    let to_url = |name: &str| {
        format!(
            "sqlite://{}",
            dir.join(name).to_string_lossy().replace('\\', "/")
        )
    };
    vec![
        DataSourceConfig {
            name: "primary".to_string(),
            kind: DbKind::Sqlite,
            url: to_url("primary.db"),
            migrations: "sqlite/primary".to_string(),
            run_migrations: true,
            max_connections: 5,
        },
        DataSourceConfig {
            name: "analytics".to_string(),
            kind: DbKind::Sqlite,
            url: to_url("analytics.db"),
            migrations: "sqlite/analytics".to_string(),
            run_migrations: true,
            max_connections: 5,
        },
    ]
}

/// 启动一个「真实」的测试服务：建池 → 跑迁移 → 组装路由。
async fn setup() -> (Router, AppState, PathBuf) {
    let dir = unique_test_dir();
    let state = bootstrap(test_config(), test_datasources(&dir), "primary".to_string())
        .await
        .expect("启动测试服务失败");
    let app = build_app(state.clone());
    (app, state, dir)
}

/// 发起一次请求，返回 (HTTP 状态码, 解析后的 JSON)。
async fn call(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let payload = body
        .map(|value| Body::from(value.to_string()))
        .unwrap_or_else(Body::empty);
    let request = builder.body(payload).expect("构造请求失败");

    let response = app.clone().oneshot(request).await.expect("请求执行失败");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("读取响应体失败")
        .to_bytes();
    let json = serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null);
    (status, json)
}

/// 登录并返回 token。
async fn login(app: &Router, username: &str, password: &str) -> String {
    let (status, body) = call(
        app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "username": username, "password": password })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "登录失败：{body}");
    body["data"]["token"]
        .as_str()
        .expect("响应里没有 token")
        .to_string()
}

// ---------------------------------------------------------------------------
// 1. 健康检查
// ---------------------------------------------------------------------------
#[tokio::test]
async fn 健康检查返回两个数据源() {
    let (app, _state, dir) = setup().await;

    let (status, body) = call(&app, "GET", "/api/health", None, None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["code"], 0);
    assert_eq!(body["message"], "ok");
    assert_eq!(body["data"]["status"], "ok");
    let datasources = body["data"]["datasources"].as_array().unwrap();
    assert_eq!(
        datasources.len(),
        2,
        "应当列出 primary 与 analytics 两个数据源"
    );
    let names: Vec<&str> = datasources
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"primary"));
    assert!(names.contains(&"analytics"));
    for item in datasources {
        assert_eq!(item["ok"], true);
        assert_eq!(item["kind"], "sqlite");
    }

    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 1.5 监控大屏
// ---------------------------------------------------------------------------

/// 大屏接口一次返回整屏数据，且不需要 token 时必须被拒绝。
#[tokio::test]
async fn 监控大屏接口返回整屏数据() {
    let (app, _state, dir) = setup().await;

    // 未登录访问大屏 → 401
    let (status, _body) = call(&app, "GET", "/api/screen/overview", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "大屏必须登录后才能访问");

    let token = login(&app, "admin", "admin123456").await;
    let (status, body) = call(&app, "GET", "/api/screen/overview", Some(&token), None).await;

    assert_eq!(status, StatusCode::OK, "响应：{body}");
    assert_eq!(body["code"], 0);
    let data = &body["data"];

    // 顶部核心指标
    let totals = &data["totals"];
    assert!(totals["totalRequests"].is_i64(), "请求总数应当是整数");
    assert!(totals["errorRate"].is_f64(), "错误率应当是数字");
    assert!(totals["cpuUsage"].is_f64());
    assert!(totals["memoryUsage"].is_f64());

    // 趋势图：标签、访问量、错误数三组序列长度一致
    let labels = data["trend"]["labels"].as_array().unwrap();
    let visits = data["trend"]["visits"].as_array().unwrap();
    let errors = data["trend"]["errors"].as_array().unwrap();
    assert_eq!(labels.len(), 12, "趋势图应有 12 个时间点");
    assert_eq!(labels.len(), visits.len());
    assert_eq!(labels.len(), errors.len());

    // 排行、分布、地区、告警、服务列表都应有数据
    assert!(!data["ranking"]["names"].as_array().unwrap().is_empty());
    assert!(!data["distribution"]["names"].as_array().unwrap().is_empty());
    assert_eq!(data["regions"].as_array().unwrap().len(), 5);
    assert_eq!(data["alerts"].as_array().unwrap().len(), 8);
    assert_eq!(data["services"].as_array().unwrap().len(), 6);

    // 告警级别必须是约定的三种之一
    for alert in data["alerts"].as_array().unwrap() {
        let level = alert["level"].as_str().unwrap();
        assert!(
            ["critical", "warning", "info"].contains(&level),
            "未知的告警级别：{level}"
        );
    }

    // 服务状态同理
    for service in data["services"].as_array().unwrap() {
        let status_value = service["status"].as_str().unwrap();
        assert!(
            ["up", "warn", "down"].contains(&status_value),
            "未知的服务状态：{status_value}"
        );
    }

    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 2. 登录
// ---------------------------------------------------------------------------
#[tokio::test]
async fn 管理员登录成功并返回权限星号() {
    let (app, _state, dir) = setup().await;

    let (status, body) = call(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "username": "admin", "password": "admin123456" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "登录响应：{body}");
    assert_eq!(body["code"], 0);
    let data = &body["data"];
    assert!(data["token"].as_str().unwrap().len() > 20, "应该返回 JWT");
    assert_eq!(data["tokenType"], "Bearer");
    assert_eq!(data["expiresIn"], 7200);
    assert_eq!(data["user"]["username"], "admin");
    assert_eq!(data["user"]["nickname"], "超级管理员");
    assert_eq!(data["roles"][0], "admin");
    assert_eq!(data["permissions"][0], "*");
    // 密码哈希绝不能出现在响应里
    assert!(!body.to_string().contains("argon2"));

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn 密码错误返回401且提示是中文() {
    let (app, _state, dir) = setup().await;

    let (status, body) = call(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "username": "admin", "password": "wrong-password" })),
    )
    .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], 401);
    let message = body["message"].as_str().unwrap();
    assert!(
        message.contains("密码") || message.contains("账号"),
        "提示应为中文：{message}"
    );

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn 停用账号不能登录() {
    let (app, _state, dir) = setup().await;

    let (status, body) = call(
        &app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "username": "lisi", "password": "lisi123456" })),
    )
    .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["message"].as_str().unwrap().contains("停用"));

    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 3. 动态菜单
// ---------------------------------------------------------------------------
#[tokio::test]
async fn 管理员取到契约规定的路由树() {
    let (app, _state, dir) = setup().await;
    let token = login(&app, "admin", "admin123456").await;

    let (status, body) = call(&app, "GET", "/api/menus/routes", Some(&token), None).await;

    assert_eq!(status, StatusCode::OK, "响应：{body}");
    let routes = body["data"].as_array().unwrap();

    // 顶级路由：首页 / 系统管理 / 监控大屏 / 示例页面
    // （V3__add_screen_menu.sql 新增了「监控大屏」，所以这里从 3 个变成了 4 个）
    assert_eq!(routes.len(), 4);
    let system = routes
        .iter()
        .find(|node| node["path"] == "/system")
        .expect("应当存在 /system 目录");
    assert_eq!(system["name"], "System");
    assert_eq!(system["component"], "Layout");
    assert_eq!(system["redirect"], "/system/user");
    assert_eq!(system["meta"]["title"], "系统管理");
    assert_eq!(system["meta"]["icon"], "Setting");
    assert_eq!(system["meta"]["hidden"], false);
    assert_eq!(system["meta"]["keepAlive"], true);
    assert_eq!(system["meta"]["alwaysShow"], true);
    assert_eq!(system["meta"]["order"], 2);

    // 「监控大屏」是 V3 新增的顶级菜单，验证它确实被下发到前端
    let screen = routes
        .iter()
        .find(|node| node["path"] == "/screen")
        .expect("应当存在 /screen 监控大屏");
    assert_eq!(screen["component"], "views/screen/index");
    assert_eq!(screen["meta"]["title"], "监控大屏");
    assert_eq!(screen["meta"]["icon"], "Monitor");
    assert_eq!(screen["meta"]["permission"], "dashboard:view");
    assert_eq!(screen["meta"]["order"], 3);

    let user = system["children"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["path"] == "user")
        .expect("系统管理下应当有用户管理");
    assert_eq!(user["name"], "SystemUser");
    assert_eq!(user["component"], "views/system/user/index");
    assert_eq!(user["meta"]["permission"], "system:user:list");
    assert_eq!(user["meta"]["order"], 1);
    assert_eq!(user["children"].as_array().unwrap().len(), 0);

    // 按钮（F）不会出现在路由树里
    let text = body.to_string();
    assert!(!text.contains("用户新增"), "按钮不应出现在路由树中");

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn 普通用户只能看到授权的菜单() {
    let (app, _state, dir) = setup().await;
    let token = login(&app, "zhangsan", "zhangsan123456").await;

    let (status, body) = call(&app, "GET", "/api/menus/routes", Some(&token), None).await;

    assert_eq!(status, StatusCode::OK);
    let routes = body["data"].as_array().unwrap();
    // zhangsan 的角色只授权了 1(首页) 2(系统管理) 3(用户管理)
    assert_eq!(routes.len(), 2, "普通用户不应看到示例页面");
    let system = routes
        .iter()
        .find(|node| node["path"] == "/system")
        .unwrap();
    let children = system["children"].as_array().unwrap();
    assert_eq!(children.len(), 1);
    assert_eq!(children[0]["path"], "user");

    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 4. 认证与权限
// ---------------------------------------------------------------------------
#[tokio::test]
async fn 没有token访问受保护接口返回401() {
    let (app, _state, dir) = setup().await;

    let (status, body) = call(&app, "GET", "/api/users", None, None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], 401);
    assert!(!body["message"].as_str().unwrap().is_empty());

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn token无效返回401() {
    let (app, _state, dir) = setup().await;

    let (status, _body) = call(&app, "GET", "/api/users", Some("not-a-valid-token"), None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn 权限不足返回403() {
    let (app, _state, dir) = setup().await;
    // zhangsan 只有 system:user:list / system:user:create，没有删除权限
    let token = login(&app, "zhangsan", "zhangsan123456").await;

    let (status, body) = call(&app, "DELETE", "/api/users/2", Some(&token), None).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], 403);
    assert!(body["message"].as_str().unwrap().contains("权限"));

    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 5. 用户增删改查
// ---------------------------------------------------------------------------
#[tokio::test]
async fn 用户增删改查全流程() {
    let (app, _state, dir) = setup().await;
    let token = login(&app, "admin", "admin123456").await;

    // 新增
    let (status, body) = call(
        &app,
        "POST",
        "/api/users",
        Some(&token),
        Some(json!({
            "username": "wangwu",
            "password": "wangwu123456",
            "nickname": "王五",
            "email": "wangwu@example.com",
            "deptId": 2,
            "roleIds": [2]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "新增失败：{body}");
    let new_id = body["data"]["id"].as_i64().expect("新增应返回 id");

    // 列表里能看到
    let (status, body) = call(
        &app,
        "GET",
        "/api/users?page=1&pageSize=10&keyword=wangwu",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["total"], 1);
    assert_eq!(body["data"]["page"], 1);
    assert_eq!(body["data"]["pageSize"], 10);
    let item = &body["data"]["list"][0];
    assert_eq!(item["username"], "wangwu");
    assert_eq!(item["nickname"], "王五");
    assert_eq!(item["deptName"], "研发部");
    assert_eq!(item["roles"][0]["roleCode"], "operator");
    // 密码哈希不能泄露
    assert!(!body.to_string().contains("argon2"));

    // 详情
    let (status, body) = call(
        &app,
        "GET",
        &format!("/api/users/{new_id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["username"], "wangwu");

    // 修改
    let (status, body) = call(
        &app,
        "PUT",
        &format!("/api/users/{new_id}"),
        Some(&token),
        Some(json!({ "nickname": "王五改", "phone": "13800000000" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "修改失败：{body}");
    let (_status, body) = call(
        &app,
        "GET",
        &format!("/api/users/{new_id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(body["data"]["nickname"], "王五改");
    assert_eq!(body["data"]["phone"], "13800000000");

    // 删除
    let (status, _body) = call(
        &app,
        "DELETE",
        &format!("/api/users/{new_id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 删掉之后查不到 → 404
    let (status, body) = call(
        &app,
        "GET",
        &format!("/api/users/{new_id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], 404);

    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 6. 迁移幂等性
// ---------------------------------------------------------------------------
#[tokio::test]
async fn 第二次启动不会重复执行迁移() {
    let dir = unique_test_dir();
    let datasources = test_datasources(&dir);

    // 第一次启动：执行两个脚本
    let state = bootstrap(test_config(), datasources.clone(), "primary".to_string())
        .await
        .expect("第一次启动失败");
    let primary = state.registry.primary();
    let count_sql = primary.sql("SELECT COUNT(*) FROM flyway_schema_history");
    let row = sqlx::query(&count_sql)
        .fetch_one(&primary.pool)
        .await
        .unwrap();
    let first_count: i64 = row.try_get(0).unwrap();
    // V1 建表 + V2 种子数据 + V3 新增「监控大屏」菜单 = 3 个脚本
    assert_eq!(first_count, 3, "primary 应执行 V1、V2、V3 三个脚本");

    // 第二次启动：脚本已存在且校验和一致 → 全部跳过
    let state2 = bootstrap(test_config(), datasources, "primary".to_string())
        .await
        .expect("第二次启动失败");
    let primary2 = state2.registry.primary();
    let row = sqlx::query(&count_sql)
        .fetch_one(&primary2.pool)
        .await
        .unwrap();
    let second_count: i64 = row.try_get(0).unwrap();
    assert_eq!(second_count, first_count, "重复启动不应新增迁移记录");

    // 校验和确实被记录下来了
    let checksum_sql =
        primary2.sql("SELECT checksum FROM flyway_schema_history ORDER BY version ASC");
    let rows = sqlx::query(&checksum_sql)
        .fetch_all(&primary2.pool)
        .await
        .unwrap();
    assert_eq!(rows.len(), 3);
    for row in rows {
        let checksum: String = row.try_get(0).unwrap();
        assert_eq!(checksum.len(), 64, "checksum 应该是 64 位十六进制 SHA-256");
    }

    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 7. 跨数据源：操作日志写在 analytics 库
// ---------------------------------------------------------------------------
#[tokio::test]
async fn 操作日志写入analytics数据源() {
    let (app, state, dir) = setup().await;
    let token = login(&app, "admin", "admin123456").await;

    // 触发一次写操作
    let (status, _body) = call(
        &app,
        "POST",
        "/api/configs",
        Some(&token),
        Some(json!({ "configKey": "test.key", "configValue": "1", "configName": "测试参数" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // analytics 数据源里应该有记录，并且参数里的敏感字段被过滤
    let analytics = state
        .registry
        .get("analytics")
        .expect("缺少 analytics 数据源");
    let sql = analytics.sql(
        "SELECT username, module, action, method, path, params FROM operation_log ORDER BY id ASC",
    );
    let rows = sqlx::query(&sql).fetch_all(&analytics.pool).await.unwrap();
    assert!(!rows.is_empty(), "analytics 数据源应当记录操作日志");
    let row = &rows[rows.len() - 1];
    let username: String = row.try_get("username").unwrap();
    let module: String = row.try_get("module").unwrap();
    let action: String = row.try_get("action").unwrap();
    let method: String = row.try_get("method").unwrap();
    let path: String = row.try_get("path").unwrap();
    let params: String = row.try_get("params").unwrap();
    assert_eq!(username, "admin");
    assert_eq!(module, "参数配置");
    assert_eq!(action, "新增");
    assert_eq!(method, "POST");
    assert_eq!(path, "/api/configs");
    assert!(params.contains("test.key"));

    // 登录请求的密码必须被过滤掉
    let login_sql = analytics.sql(
        "SELECT params FROM operation_log WHERE path = '/api/auth/login' ORDER BY id ASC LIMIT 1",
    );
    let row = sqlx::query(&login_sql)
        .fetch_optional(&analytics.pool)
        .await
        .unwrap()
        .expect("登录请求也应写操作日志");
    let params: String = row.try_get(0).unwrap();
    assert!(
        !params.contains("admin123456"),
        "日志里不能出现明文密码：{params}"
    );
    assert!(params.contains("***"), "敏感字段应被替换成 ***：{params}");

    let _ = std::fs::remove_dir_all(dir);
}
