//! 在架构中的位置：配置层。负责读 `.env`（进程环境变量）与 `config/datasources.toml`（多数据源定义）。
//! 初学者先看这里：后端的配置分成两类——
//!   1)「应用配置」：端口、JWT 密钥等，来自 `.env`（12-factor 做法，不进版本库）；
//!   2)「数据源配置」：有哪些数据库、连到哪里、迁移脚本放哪，来自 `config/datasources.toml`。
//!   新增一个数据源只需要在 TOML 里加一段 `[xxx]`，代码不用改——这就是「配置化多数据源」。
//! 用到的 API / 关键依赖：`dotenvy`（加载 .env）、`toml`（解析 TOML）、`serde`（反序列化）。
//!
//! 契约对应：CONTRACT.md 第 3 节「后端配置」。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::db::pool::{DataSourceConfig, DbKind};
use crate::error::AppError;

/// 应用级配置（来自 `.env` / 进程环境变量）。
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// 监听地址，默认 127.0.0.1。
    pub host: String,
    /// 监听端口，默认 3000。
    pub port: u16,
    /// 允许跨域访问的前端地址列表（Vite 开发服务器）。
    pub cors_origins: Vec<String>,
    /// JWT 签名密钥。生产环境必须替换成长随机串。
    pub jwt_secret: String,
    /// Token 有效期（秒），默认 7200。
    pub jwt_expires_in: i64,
    /// 运行环境：development / production。
    pub env: String,
    /// 数据源配置文件路径（相对 backend 目录）。
    pub datasources_file: PathBuf,
}

impl AppConfig {
    /// 从环境变量读取应用配置。
    ///
    /// 做什么：逐个读取 `APP_HOST` / `APP_PORT` / ... 并给出默认值。
    /// 为什么要有默认值：初学者 clone 下来不配 `.env` 也能直接 `cargo run` 跑起来。
    pub fn from_env() -> Result<Self, AppError> {
        // dotenvy：读取 backend/.env 并把变量注入进程环境；文件不存在时忽略（返回 Ok）。
        // 注意它不会覆盖「已经存在的环境变量」，这样 CI 里用真实环境变量覆盖本地配置更方便。
        let _ = dotenvy::dotenv();

        let host = std::env::var("APP_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = std::env::var("APP_PORT")
            .unwrap_or_else(|_| "3000".to_string())
            .parse::<u16>()
            .map_err(|_| AppError::BadRequest("APP_PORT 必须是数字".to_string()))?;
        let cors_origins = std::env::var("APP_CORS_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://127.0.0.1:5173".to_string())
            .split(',')
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>();
        let jwt_secret = std::env::var("JWT_SECRET")
            .unwrap_or_else(|_| "change-me-to-a-long-random-string".to_string());
        let jwt_expires_in = std::env::var("JWT_EXPIRES_IN")
            .unwrap_or_else(|_| "7200".to_string())
            .parse::<i64>()
            .map_err(|_| AppError::BadRequest("JWT_EXPIRES_IN 必须是数字".to_string()))?;
        let env = std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
        let datasources_file = std::env::var("APP_DATASOURCES_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| backend_dir().join("config").join("datasources.toml"));

        Ok(Self {
            host,
            port,
            cors_origins,
            jwt_secret,
            jwt_expires_in,
            env,
            datasources_file,
        })
    }

    /// 是否生产环境。生产环境会拒绝使用默认 JWT 密钥启动。
    pub fn is_production(&self) -> bool {
        self.env.eq_ignore_ascii_case("production")
    }
}

/// backend 目录的绝对路径。
///
/// 为什么用 `CARGO_MANIFEST_DIR`：它是编译期写死的 Cargo.toml 所在目录，
/// 这样无论你从哪个工作目录启动程序，`./data/primary.db` 都能稳定落到 backend/data 下。
pub fn backend_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// 迁移脚本根目录：`backend/migrations`。
pub fn migrations_root() -> PathBuf {
    backend_dir().join("migrations")
}

/// `datasources.toml` 里单个数据源的原始结构。
#[derive(Debug, Clone, Deserialize)]
struct RawDataSource {
    /// sqlite | mysql | postgres
    kind: String,
    /// 连接串。sqlite 时允许 `sqlite://./data/x.db` 或直接 `./data/x.db`。
    url: String,
    /// 迁移脚本目录（相对 backend/migrations/），例如 `sqlite/primary`。
    #[serde(default)]
    migrations: String,
    /// 启动时是否自动执行迁移。
    #[serde(default = "default_true")]
    run_migrations: bool,
    /// 连接池最大连接数。
    #[serde(default = "default_max_connections")]
    max_connections: u32,
}

fn default_true() -> bool {
    true
}

fn default_max_connections() -> u32 {
    10
}

/// 读取 `datasources.toml`，返回「默认数据源名 + 全部数据源配置」。
///
/// 做什么：把 TOML 里的 `[primary]`、`[analytics]` 等小节解析成 `DataSourceConfig` 列表。
/// 为什么用 `toml::Value` 手动遍历而不是 derive：TOML 的「一张表 + 若干子表」结构
///   用 Value 遍历更直观，读者一眼就能看懂每个数据源需要哪几个字段。
pub fn load_datasources(path: &Path) -> Result<(String, Vec<DataSourceConfig>), AppError> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        AppError::BadRequest(format!(
            "读取数据源配置失败：{}（路径 {}）",
            e,
            path.display()
        ))
    })?;
    let value: toml::Value = toml::from_str(&raw)
        .map_err(|e| AppError::BadRequest(format!("数据源配置 TOML 格式错误：{e}")))?;

    let table = value
        .as_table()
        .ok_or_else(|| AppError::BadRequest("数据源配置必须是 TOML 表结构".to_string()))?;

    // `default = "primary"` 指定默认数据源；缺省时用第一个数据源的名字。
    let default_name = table
        .get("default")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_default();

    let mut configs: Vec<DataSourceConfig> = Vec::new();
    for (name, item) in table.iter() {
        // `default` 不是数据源，跳过。
        if name == "default" {
            continue;
        }
        let item = item
            .as_table()
            .ok_or_else(|| AppError::BadRequest(format!("数据源 [{name}] 的配置必须是表结构")))?;
        let raw_ds: RawDataSource = toml::Value::Table(item.clone())
            .try_into()
            .map_err(|e| AppError::BadRequest(format!("数据源 [{name}] 配置错误：{e}")))?;

        let kind = DbKind::parse(&raw_ds.kind)
            .map_err(|e| AppError::BadRequest(format!("数据源 [{name}]：{e}")))?;

        configs.push(DataSourceConfig {
            name: name.clone(),
            kind,
            url: raw_ds.url,
            migrations: raw_ds.migrations,
            run_migrations: raw_ds.run_migrations,
            max_connections: raw_ds.max_connections,
        });
    }

    if configs.is_empty() {
        return Err(AppError::BadRequest(
            "数据源配置为空，至少要配置一个数据源".to_string(),
        ));
    }

    let default_name = if default_name.is_empty() {
        configs[0].name.clone()
    } else {
        default_name
    };
    if !configs.iter().any(|c| c.name == default_name) {
        return Err(AppError::BadRequest(format!(
            "default = \"{default_name}\" 指向的数据源不存在"
        )));
    }

    Ok((default_name, configs))
}

/// 供测试使用的辅助：把「名称 → 配置」映射回列表，保持顺序稳定。
pub fn configs_from_map(map: HashMap<String, DataSourceConfig>) -> Vec<DataSourceConfig> {
    let mut list: Vec<DataSourceConfig> = map.into_values().collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}
