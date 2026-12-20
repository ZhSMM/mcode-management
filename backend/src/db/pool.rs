//! 在架构中的位置：数据库基础设施层。定义「数据源注册表」——项目里所有数据库连接都从这里拿。
//! 初学者先看这里：先理解三个概念——
//!   1) `DbKind`：数据库种类（sqlite / mysql / postgres）。不同引擎 SQL 语法有差异，靠它分支处理。
//!   2) `DataSource`：**一个**数据库连接池 + 它的迁移目录 + 迁移开关。
//!   3) `DataSourceRegistry`：所有 `DataSource` 的集合，用 HashMap 按名字查找，并指定「默认数据源」。
//!   项目里 primary 放业务表，analytics 放操作日志表——两者互不影响，各自有独立迁移历史。
//! 用到的 API / 关键依赖：`sqlx::any::{AnyPool, AnyPoolOptions}`（统一三种引擎的运行时查询）、
//!   `sqlx::Transaction`、`sqlx::Row`。
//!
//! 契约对应：CONTRACT.md 第 3.2 节（多数据源配置）、第 10 节「跨引擎兼容」。
//!   - 业务 SQL 一律写 `?` 占位符；写到 Postgres 数据源时由本文件改写成 `$1,$2,...`。
//!   - 布尔一律以 INTEGER 0/1 存库；时间一律存 TEXT（`YYYY-MM-DD HH:MM:SS`）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sqlx::any::AnyPoolOptions;
use sqlx::{Any, AnyPool, Row, Transaction};

use crate::error::AppError;

/// 数据库引擎种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbKind {
    /// SQLite：单文件数据库，本项目的默认选择，零部署。
    Sqlite,
    /// MySQL / MariaDB。
    MySql,
    /// PostgreSQL。
    Postgres,
}

impl DbKind {
    /// 解析配置里的 `kind` 字符串。
    ///
    /// 做什么：把 TOML 里的 `"sqlite"` 变成 `DbKind::Sqlite`。
    /// 为什么拼错误信息：配置写错了要能立刻看出来，而不是等到建连接时才报一堆无关错误。
    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "sqlite" | "sqlite3" => Ok(DbKind::Sqlite),
            "mysql" | "mariadb" => Ok(DbKind::MySql),
            "postgres" | "postgresql" => Ok(DbKind::Postgres),
            other => Err(AppError::BadRequest(format!(
                "不支持的数据库类型：{other}（支持 sqlite / mysql / postgres）"
            ))),
        }
    }

    /// 引擎名字符串（用于日志与迁移目录名）。
    pub fn as_str(&self) -> &'static str {
        match self {
            DbKind::Sqlite => "sqlite",
            DbKind::MySql => "mysql",
            DbKind::Postgres => "postgres",
        }
    }
}

/// 单个数据源的**配置**（还没有连接池）。
#[derive(Debug, Clone)]
pub struct DataSourceConfig {
    /// 数据源名字，例如 `primary`、`analytics`。
    pub name: String,
    /// 数据库引擎种类。
    pub kind: DbKind,
    /// 连接串。sqlite 时允许 `sqlite://./data/x.db` 或 `./data/x.db`。
    pub url: String,
    /// 迁移脚本目录（相对 `backend/migrations/`），例如 `sqlite/primary`。
    pub migrations: String,
    /// 启动时是否自动执行迁移。
    pub run_migrations: bool,
    /// 连接池最大连接数。
    pub max_connections: u32,
}

/// 单个数据源的**运行时对象**（连接池 + 迁移信息）。
#[derive(Debug, Clone)]
pub struct DataSource {
    /// 数据源名字。
    pub name: String,
    /// 数据库引擎种类。
    pub kind: DbKind,
    /// 该数据源独占的连接池。
    pub pool: AnyPool,
    /// 该数据源的迁移脚本目录（绝对路径）。
    pub migrations_dir: PathBuf,
    /// 是否在启动时自动迁移。
    pub run_migrations: bool,
}

impl DataSource {
    /// 按引擎改写 SQL。
    ///
    /// 做什么：Postgres 的占位符是 `$1,$2,...`，其余引擎是 `?`。
    ///   所以业务 SQL 统一写 `?`，只有落到 Postgres 数据源时才在这里转换。
    /// 为什么这么设计：业务代码不用到处判断引擎，写一次 SQL 就能在三种数据库上跑。
    pub fn sql(&self, sql: &str) -> String {
        match self.kind {
            DbKind::Postgres => rewrite_placeholders(sql),
            _ => sql.to_string(),
        }
    }

    /// 健康检查： ping 一下连接池。
    ///
    /// 做什么：真正发一条 `SELECT 1` 验证连接可用，而不是只看配置存在。
    pub async fn ping(&self) -> bool {
        let sql = self.sql("SELECT 1");
        sqlx::query(&sql).fetch_one(&self.pool).await.is_ok()
    }
}

/// 数据源注册表：按名字管理所有数据源，并记录默认数据源。
#[derive(Debug, Clone)]
pub struct DataSourceRegistry {
    /// 默认数据源名（例如 `primary`）。
    pub default: String,
    /// 全部数据源，key 是数据源名。
    pub sources: HashMap<String, DataSource>,
}

impl DataSourceRegistry {
    /// 按名字取数据源。
    pub fn get(&self, name: &str) -> Option<&DataSource> {
        self.sources.get(name)
    }

    /// 取默认数据源（业务表都在这里）。
    ///
    /// 为什么用 `expect` 而不是返回 Option：默认数据源在启动时已经校验过存在性，
    ///   这里再返回 Option 只会让每个调用点都写一遍 unwrap，反而更容易出错。
    pub fn primary(&self) -> &DataSource {
        self.sources
            .get(&self.default)
            .unwrap_or_else(|| panic!("默认数据源 {} 不存在", self.default))
    }

    /// 全部数据源名（按字母排序，保证健康检查输出稳定）。
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.sources.keys().cloned().collect();
        names.sort();
        names
    }
}

/// 判断一段路径文本是不是「绝对路径」。
///
/// 做什么：在操作系统自己的判断之外，额外识别 **Windows 盘符形式**（`C:/...`、`C:\...`）。
///
/// 为什么：Rust 的 `Path::is_absolute()` **行为依赖运行平台**——
///   在 Windows 上 `C:/data/x.db` 是绝对路径；
///   在 Linux 上它不是（Linux 只把以 `/` 开头的当绝对路径），
///   于是同一个 `datasources.toml` 在两个平台上的解析结果不一样：
///   Linux 上会被当成相对路径拼到 backend 目录后面，
///   得到 `/opt/app/backend/C:/data/x.db` 这种谁也打不开的路径。
///
///   配置文件是**数据**，它的含义不应该因为「服务部署在哪台机器上」而改变。
///   所以这里把盘符判断写死，让行为在任何平台上一致。
///   （代价是：在 Linux 上真填一个 `C:/...` 路径仍然打不开——但那是配置写错了，
///     至少报错信息指向的是「文件不存在」，而不是一个诡异的拼接路径。）
fn is_absolute_path(raw: &str) -> bool {
    if Path::new(raw).is_absolute() {
        return true;
    }
    // Windows 盘符形式：至少 3 个字符 —— 字母 + ':' + '/' 或 '\'
    let bytes = raw.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
    {
        return true;
    }
    // Unix 根路径形式（以 '/' 开头）。
    // 在 Windows 上 Rust 认为它不是绝对路径（没有盘符），
    // 但它其实指向「当前盘符的根目录」，语义上仍然是绝对的，
    // 这里一并认定，避免同一份配置在不同平台上解析结果不同。
    raw.starts_with('/')
}

/// 把 SQLite 的配置 URL 解析成**实际文件路径**。
///
/// 做什么：剥掉 `sqlite://` 前缀，剩下的部分当作「相对 backend 目录」的路径。
///   已经是绝对路径的就原样使用。
/// 为什么这样做：契约要求 `./data/primary.db` 永远相对于 backend 目录，
///   这样不管从哪个工作目录启动服务，数据库文件位置都是一致的。
pub fn resolve_sqlite_path(url: &str) -> PathBuf {
    let raw = url
        .trim()
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite3://")
        .trim_start_matches("sqlite:");

    let path = Path::new(raw);
    // 注意这里用 is_absolute_path 而不是 Path::is_absolute()，
    // 原因见上面那个函数的注释（跨平台一致性）。
    if is_absolute_path(raw) {
        return path.to_path_buf();
    }
    crate::config::backend_dir().join(path)
}

/// 把文件路径拼成 SQLx 能识别的 SQLite 连接串。
///
/// 做什么：生成 `sqlite:C:/path/to.db?mode=rwc`。
///   - 用 `sqlite:` 而不是 `sqlite://`：带 `//` 时 URL 解析器会把 `C:` 当成主机名而报错；
///   - `mode=rwc` 表示「不存在就创建」；
///   - 路径里的反斜杠换成正斜杠，SQLite 在 Windows 上同样支持正斜杠。
pub fn sqlite_url(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    format!("sqlite:{normalized}?mode=rwc")
}

/// 创建单个数据源的连接池。
///
/// 做什么：按引擎拼出连接串 → 建立 `AnyPool` → 顺便把 SQLite 的父目录建出来。
/// 为什么 SQLite 要单独建目录：SQLite 不会自动创建 `data/` 目录，
///   第一次启动如果目录不存在会直接报 "unable to open database file"。
pub async fn create_pool(cfg: &DataSourceConfig) -> Result<AnyPool, AppError> {
    // 统一驱动必须在建立任何连接之前安装（内部用 Once 保证只装一次）。
    sqlx::any::install_default_drivers();

    let mut options = AnyPoolOptions::new();
    options = options.max_connections(cfg.max_connections.max(1));
    options = options.acquire_timeout(Duration::from_secs(10));

    let url = match cfg.kind {
        DbKind::Sqlite => {
            let path = resolve_sqlite_path(&cfg.url);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    AppError::BadRequest(format!(
                        "创建 SQLite 数据目录失败（{}）：{e}",
                        parent.display()
                    ))
                })?;
            }
            sqlite_url(&path)
        }
        DbKind::MySql | DbKind::Postgres => cfg.url.clone(),
    };

    let pool = options
        .connect(&url)
        .await
        .map_err(|e| AppError::BadRequest(format!("连接数据源 [{}] 失败：{e}", cfg.name)))?;

    tracing::info!(datasource = %cfg.name, kind = cfg.kind.as_str(), "数据源连接池已创建");
    Ok(pool)
}

/// 创建整个数据源注册表。
///
/// 做什么：按配置逐个建连接池，装进 HashMap，并校验默认数据源存在。
/// 为什么把 default 单独传进来：默认数据源名来自 TOML 的 `default = "primary"`，
///   和各个数据源自身是同级关系，不属于任何一个数据源小节。
pub async fn build_registry(
    default: &str,
    configs: Vec<DataSourceConfig>,
    migrations_root: &Path,
) -> Result<DataSourceRegistry, AppError> {
    let mut sources: HashMap<String, DataSource> = HashMap::new();

    for cfg in configs {
        let pool = create_pool(&cfg).await?;
        let migrations_dir = migrations_root.join(&cfg.migrations);
        sources.insert(
            cfg.name.clone(),
            DataSource {
                name: cfg.name,
                kind: cfg.kind,
                pool,
                migrations_dir,
                run_migrations: cfg.run_migrations,
            },
        );
    }

    if !sources.contains_key(default) {
        return Err(AppError::BadRequest(format!(
            "default = \"{default}\" 指向的数据源不存在"
        )));
    }

    Ok(DataSourceRegistry {
        default: default.to_string(),
        sources,
    })
}

/// 把 `?` 占位符改写成 Postgres 的 `$1,$2,...`。
///
/// 做什么：扫描 SQL，遇到字符串字面量之外的 `?` 就换成 `$序号`。
/// 为什么必须跳过字符串：如果 SQL 里出现 `WHERE remark = '?'`，
///   粗暴替换会把字符串里的问号也当成占位符，导致参数个数对不上。
pub fn rewrite_placeholders(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len() + 8);
    let mut index: usize = 1;
    // 先把 SQL 拆成字符数组，用下标遍历：这样既能「往前看一个字符」，
    // 又不会遇到迭代器被同时借用两次的问题。
    let chars: Vec<char> = sql.chars().collect();

    // 四种「不该被替换」的状态：单引号字符串、双引号标识符、反引号标识符、行注释。
    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    let mut i: usize = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_line_comment {
            out.push(c);
            if c == '\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_block_comment {
            out.push(c);
            if c == '*' && i + 1 < chars.len() && chars[i + 1] == '/' {
                out.push(chars[i + 1]);
                i += 2;
                in_block_comment = false;
                continue;
            }
            i += 1;
            continue;
        }
        if in_single {
            out.push(c);
            if c == '\'' {
                // 两个连续的引号是转义写法，不算字符串结束
                if i + 1 < chars.len() && chars[i + 1] == '\'' {
                    out.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            out.push(c);
            if c == '"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        if in_backtick {
            out.push(c);
            if c == '`' {
                in_backtick = false;
            }
            i += 1;
            continue;
        }

        match c {
            '-' if i + 1 < chars.len() && chars[i + 1] == '-' => {
                in_line_comment = true;
                out.push(c);
                out.push(chars[i + 1]);
                i += 2;
            }
            '/' if i + 1 < chars.len() && chars[i + 1] == '*' => {
                in_block_comment = true;
                out.push(c);
                out.push(chars[i + 1]);
                i += 2;
            }
            '\'' => {
                in_single = true;
                out.push(c);
                i += 1;
            }
            '"' => {
                in_double = true;
                out.push(c);
                i += 1;
            }
            '`' => {
                in_backtick = true;
                out.push(c);
                i += 1;
            }
            '$' if i + 1 < chars.len() && chars[i + 1] == '$' => {
                // Postgres 的 $$...$$ 美元引用字符串，整体原样拷贝
                out.push(c);
                out.push(chars[i + 1]);
                i += 2;
                while i < chars.len() {
                    out.push(chars[i]);
                    if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '$' {
                        out.push(chars[i + 1]);
                        i += 2;
                        break;
                    }
                    i += 1;
                }
            }
            '?' => {
                out.push('$');
                out.push_str(&index.to_string());
                index += 1;
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }

    out
}

/// 在**同一个事务**里取回刚刚插入的自增主键。
///
/// 做什么：按引擎选择不同的取法——SQLite 用 `last_insert_rowid()`、
///   MySQL 用 `LAST_INSERT_ID()`、Postgres 用 `lastval()`。
/// 为什么必须同一个事务：`last_insert_rowid()` 是「连接级」的函数，
///   如果 INSERT 和 SELECT 落在连接池里的两条不同连接上，就会拿到别人的 id。
///   放进事务里就等于把这一个连接固定住了。
pub async fn last_inserted_id(
    kind: DbKind,
    tx: &mut Transaction<'_, Any>,
) -> Result<i64, AppError> {
    let sql = match kind {
        DbKind::Sqlite => "SELECT last_insert_rowid() AS id",
        // MySQL 的 LAST_INSERT_ID() 返回无符号 BIGINT，CAST 成 SIGNED 才能安全取成 i64。
        DbKind::MySql => "SELECT CAST(LAST_INSERT_ID() AS SIGNED) AS id",
        DbKind::Postgres => "SELECT lastval() AS id",
    };
    let row = sqlx::query(sql).fetch_one(&mut **tx).await?;
    row.try_get::<i64, _>("id")
        .map_err(|e| AppError::Internal(format!("读取自增主键失败：{e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析数据库类型() {
        assert_eq!(DbKind::parse("sqlite").unwrap(), DbKind::Sqlite);
        assert_eq!(DbKind::parse("MySQL").unwrap(), DbKind::MySql);
        assert_eq!(DbKind::parse(" postgresql ").unwrap(), DbKind::Postgres);
        assert!(DbKind::parse("oracle").is_err());
    }

    #[test]
    fn 占位符改写只替换真正的参数位() {
        assert_eq!(rewrite_placeholders("SELECT 1"), "SELECT 1");
        assert_eq!(
            rewrite_placeholders("SELECT * FROM t WHERE a = ? AND b = ?"),
            "SELECT * FROM t WHERE a = $1 AND b = $2"
        );
        // 字符串里的问号不能被替换
        assert_eq!(
            rewrite_placeholders("SELECT * FROM t WHERE remark = 'why?' AND a = ?"),
            "SELECT * FROM t WHERE remark = 'why?' AND a = $1"
        );
        // 注释里的问号也不能被替换
        assert_eq!(
            rewrite_placeholders("SELECT 1 -- really? \n WHERE a = ?"),
            "SELECT 1 -- really? \n WHERE a = $1"
        );
        // 转义的单引号
        assert_eq!(
            rewrite_placeholders("SELECT * FROM t WHERE a = 'it''s ?' AND b = ?"),
            "SELECT * FROM t WHERE a = 'it''s ?' AND b = $1"
        );
    }

    #[test]
    fn sqlite路径去掉前缀并相对backend目录() {
        let path = resolve_sqlite_path("sqlite://./data/primary.db");
        assert!(path.is_absolute());
        assert!(path.ends_with("data/primary.db") || path.ends_with("data\\primary.db"));

        // Windows 盘符形式的绝对路径原样保留。
        // 这一条必须跨平台一致：以前直接用 Path::is_absolute()，
        // 在 Linux 上 `C:/tmp/x.db` 会被误判成相对路径、拼到 backend 目录后面，
        // 变成 `/opt/app/backend/C:/tmp/x.db` 这种打不开的路径。
        // 这是 GitHub Actions（ubuntu-latest）跑测试时抓到的真实缺陷。
        let abs = PathBuf::from("C:/tmp/x.db");
        assert_eq!(resolve_sqlite_path(&abs.to_string_lossy()), abs);
    }

    #[test]
    fn unix根路径形式也原样保留() {
        // `/data/x.db` 在 Linux 上是绝对路径，在 Windows 上 Rust 认为是「有根无盘符」。
        // 两种平台都按绝对路径处理，保证同一份配置解析结果一致。
        let abs = PathBuf::from("/data/x.db");
        assert_eq!(resolve_sqlite_path(&abs.to_string_lossy()), abs);
    }

    #[test]
    fn sqlite连接串使用mode_rwc() {
        let url = sqlite_url(Path::new("C:/tmp/x.db"));
        assert_eq!(url, "sqlite:C:/tmp/x.db?mode=rwc");
    }
}
