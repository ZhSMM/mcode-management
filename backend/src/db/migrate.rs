//! 在架构中的位置：数据库版本管理（Flyway 风格迁移器）。它负责在服务启动前把数据库结构与种子数据
//!   升级到「代码期望的版本」，并且保证**同一个版本的脚本内容不会被偷偷改掉**。
//! 初学者先看这里：迁移器解决的是「多个人、多台机器、多个环境，数据库结构怎么保持一致」的问题。
//!   规则一共四条，都写在本文件里：
//!   1) 脚本命名 `V{版本号}__{描述}.sql`，按版本号升序执行；
//!   2) 每个脚本用**独立事务**执行——失败只回滚这一个脚本，不会把数据库搞成半截状态；
//!   3) 执行过的脚本会记录在 `flyway_schema_history` 表里（版本 + 校验和 + 执行时间）；
//!   4) 已经执行过的脚本如果内容变了（checksum 对不上），**启动直接失败**，防止各环境结构悄悄分叉。
//! 用到的 API / 关键依赖：`sqlx`（运行时查询 + 事务）、`sha2`（SHA-256 校验和）、`chrono`（时间字符串）。
//!
//! 契约对应：CONTRACT.md 第 5 节「Flyway 风格迁移规范」、第 12 节验收标准第 7 条。

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use chrono::Local;
use sha2::{Digest, Sha256};
use sqlx::Row;

use crate::db::pool::{DataSource, DbKind};
use crate::error::AppError;

/// 一个迁移脚本。
#[derive(Debug, Clone)]
pub struct MigrationScript {
    /// 版本号（整数，从 1 开始递增）。
    pub version: i64,
    /// 描述（文件名里 `__` 后面的部分）。
    pub description: String,
    /// 完整文件名，例如 `V1__init_schema.sql`。
    pub file_name: String,
    /// 脚本内容的 SHA-256 校验和（十六进制）。
    pub checksum: String,
    /// 脚本正文（已做换行统一处理）。
    pub sql: String,
}

/// 历史表中一条已执行的迁移记录。
#[derive(Debug, Clone)]
pub struct AppliedMigration {
    /// 版本号。
    pub version: i64,
    /// 描述。
    pub description: String,
    /// 脚本文件名。
    pub script: String,
    /// 当时的校验和。
    pub checksum: String,
}

/// 迁移计划中每个脚本要做什么。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationAction {
    /// 已执行且校验和一致 —— 跳过。
    Skip,
    /// 未执行 —— 需要执行。
    Apply,
}

/// 迁移计划的一行。
#[derive(Debug, Clone)]
pub struct MigrationPlanItem {
    /// 对应的脚本。
    pub script: MigrationScript,
    /// 处理方式。
    pub action: MigrationAction,
}

/// 一次迁移的汇总结果（用于日志与测试断言）。
#[derive(Debug, Default, Clone)]
pub struct MigrationReport {
    /// 本次真正执行的脚本名。
    pub applied: Vec<String>,
    /// 跳过的（已执行且校验和一致）脚本名。
    pub skipped: Vec<String>,
}

/// 解析迁移脚本文件名：`V{version}__{description}.sql`。
///
/// 做什么：拆出版本号与描述；文件名不符合规范直接报错。
/// 为什么严格校验文件名：文件名就是「版本号」的唯一载体，写错了排序会乱、
///   版本号会重复，所以宁可启动失败也不要猜。
pub fn parse_script_name(file_name: &str) -> Result<(i64, String), AppError> {
    let rest = file_name.strip_prefix('V').ok_or_else(|| {
        AppError::BadRequest(format!(
            "迁移脚本 {file_name} 命名错误：必须以 V 开头，例如 V1__init.sql"
        ))
    })?;

    let (version_part, description_part) = rest.split_once("__").ok_or_else(|| {
        AppError::BadRequest(format!(
            "迁移脚本 {file_name} 命名错误：版本号与描述之间需要两个下划线，例如 V1__init.sql"
        ))
    })?;

    if version_part.is_empty() || !version_part.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::BadRequest(format!(
            "迁移脚本 {file_name} 命名错误：版本号必须是数字"
        )));
    }

    let version = version_part
        .parse::<i64>()
        .map_err(|e| AppError::BadRequest(format!("迁移脚本 {file_name} 版本号解析失败：{e}")))?;

    let description = description_part
        .strip_suffix(".sql")
        .unwrap_or(description_part)
        .to_string();

    Ok((version, description))
}

/// 规范化脚本内容：去掉 UTF-8 BOM，统一换行符为 `\n`。
///
/// 做什么：把 `\r\n`（Windows 记事本保存的换行）统一成 `\n`，并去掉文件开头的 BOM。
/// 为什么必须做：同一份脚本在 Windows 上存成 CRLF、在 Linux 上存成 LF，
///   如果直接对原始字节算校验和，两边算出来的值不同，
///   就会误判成「脚本被篡改」而拒绝启动。
pub fn normalize_content(content: &str) -> String {
    let without_bom = content.strip_prefix('\u{feff}').unwrap_or(content);
    without_bom.replace("\r\n", "\n").replace('\r', "\n")
}

/// 计算脚本内容的 SHA-256 校验和（十六进制小写）。
///
/// 做什么：对**规范化后**的内容做 SHA-256，输出 64 位十六进制字符串。
/// 为什么用 SHA-256：Flyway 官方用的也是 CRC32，但 SHA-256 碰撞概率更低，Rust 生态里 `sha2` 很成熟。
pub fn compute_checksum(content: &str) -> String {
    let normalized = normalize_content(content);
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// 把 SQL 脚本切成一条条独立的语句。
///
/// 做什么：按 `;` 切分，但会跳过字符串字面量、注释、括号里的分号。
/// 为什么需要切分：SQLx 一次 `execute` 只接受一条语句（多语句只有 SQLite 驱动支持，
///   而且那个行为已被官方废弃）。迁移脚本里通常有几十条建表语句，必须逐条执行。
pub fn split_statements(sql: &str) -> Vec<String> {
    let mut statements: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = sql.chars().peekable();

    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while let Some(c) = chars.next() {
        if in_line_comment {
            current.push(c);
            if c == '\n' {
                in_line_comment = false;
            }
            continue;
        }
        if in_block_comment {
            current.push(c);
            if c == '*' && chars.peek() == Some(&'/') {
                current.push(chars.next().unwrap());
                in_block_comment = false;
            }
            continue;
        }
        if in_single {
            current.push(c);
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    current.push(chars.next().unwrap());
                } else {
                    in_single = false;
                }
            }
            continue;
        }
        if in_double {
            current.push(c);
            if c == '"' {
                in_double = false;
            }
            continue;
        }
        if in_backtick {
            current.push(c);
            if c == '`' {
                in_backtick = false;
            }
            continue;
        }

        match c {
            '-' if chars.peek() == Some(&'-') => {
                in_line_comment = true;
                current.push(c);
                current.push(chars.next().unwrap());
            }
            '/' if chars.peek() == Some(&'*') => {
                in_block_comment = true;
                current.push(c);
                current.push(chars.next().unwrap());
            }
            '\'' => {
                in_single = true;
                current.push(c);
            }
            '"' => {
                in_double = true;
                current.push(c);
            }
            '`' => {
                in_backtick = true;
                current.push(c);
            }
            ';' => {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    statements.push(trimmed.to_string());
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }

    let trimmed = current.trim();
    if !trimmed.is_empty() {
        statements.push(trimmed.to_string());
    }
    statements
}

/// 扫描迁移目录，返回按版本号升序排列的脚本列表。
///
/// 做什么：读目录下所有 `V*.sql`，解析版本号与描述，检测**版本号重复**，并计算校验和。
/// 为什么重复要报错：两个同版本号脚本意味着「到底该执行哪个」无法确定，属于迁移脚本写错了。
pub fn scan_scripts(dir: &Path) -> Result<Vec<MigrationScript>, AppError> {
    if !dir.exists() {
        return Err(AppError::BadRequest(format!(
            "迁移目录不存在：{}",
            dir.display()
        )));
    }

    let mut scripts: Vec<MigrationScript> = Vec::new();
    let mut seen: HashMap<i64, String> = HashMap::new();

    let entries = std::fs::read_dir(dir)?;
    for entry in entries {
        let entry = entry?;
        let file_name = entry.file_name().to_string_lossy().to_string();
        if !file_name.starts_with('V') || !file_name.ends_with(".sql") {
            continue;
        }

        let (version, description) = parse_script_name(&file_name)?;
        if let Some(existing) = seen.get(&version) {
            return Err(AppError::BadRequest(format!(
                "迁移脚本版本号重复：V{version} 同时对应 {existing} 与 {file_name}"
            )));
        }
        seen.insert(version, file_name.clone());

        let content = std::fs::read_to_string(entry.path())?;
        let checksum = compute_checksum(&content);
        scripts.push(MigrationScript {
            version,
            description,
            file_name,
            checksum,
            sql: normalize_content(&content),
        });
    }

    // 按版本号升序 —— Flyway 的核心规则：新版本永远在后面执行。
    scripts.sort_by_key(|s| s.version);
    Ok(scripts)
}

/// 根据「磁盘上的脚本」与「历史表里的记录」计算迁移计划。
///
/// 做什么：
///   - 已执行且校验和一致 → 跳过；
///   - 已执行但校验和不同 → 报错（这是 Flyway 的 validate，用来防止脚本被偷改）；
///   - 已执行但本地找不到对应脚本 → 报错（历史与代码已经对不上）；
///   - 未执行 → 执行。
/// 为什么校验和不一致必须启动失败：如果允许继续，环境 A 用新脚本、环境 B 用老脚本，
///   同样的「版本号」在两个环境里其实是两套结构，排查问题会非常痛苦。
pub fn plan_migrations(
    scripts: &[MigrationScript],
    applied: &[AppliedMigration],
) -> Result<Vec<MigrationPlanItem>, AppError> {
    let applied_map: HashMap<i64, &AppliedMigration> =
        applied.iter().map(|m| (m.version, m)).collect();

    // 历史里有、磁盘上没有的脚本 → 报错
    for migration in applied {
        if !scripts.iter().any(|s| s.version == migration.version) {
            return Err(AppError::BadRequest(format!(
                "迁移校验失败：版本 V{}（{}）已执行过，但本地找不到对应脚本，请恢复该文件或人工修复数据库",
                migration.version, migration.script
            )));
        }
    }

    let mut plan = Vec::with_capacity(scripts.len());
    for script in scripts {
        let action = match applied_map.get(&script.version) {
            Some(history) => {
                if history.checksum != script.checksum {
                    return Err(AppError::BadRequest(format!(
                        "迁移校验失败：脚本 {} 的内容与已执行版本不一致（历史 checksum={}，当前 checksum={}）。\
                         已执行的迁移不允许修改，请新增一个版本号。",
                        script.file_name, history.checksum, script.checksum
                    )));
                }
                MigrationAction::Skip
            }
            None => MigrationAction::Apply,
        };
        plan.push(MigrationPlanItem {
            script: script.clone(),
            action,
        });
    }
    Ok(plan)
}

/// 历史表建表语句（按引擎分支）。
///
/// 做什么：返回 `CREATE TABLE IF NOT EXISTS flyway_schema_history ...`。
/// 为什么按引擎分支：主键自增语法三种引擎不同——SQLite 用 `AUTOINCREMENT`、
///   MySQL 用 `AUTO_INCREMENT`、Postgres 用 `SERIAL`，写错会直接建表失败。
pub fn history_table_ddl(kind: DbKind) -> &'static str {
    match kind {
        DbKind::Sqlite => {
            "CREATE TABLE IF NOT EXISTS flyway_schema_history (
                installed_rank INTEGER PRIMARY KEY AUTOINCREMENT,
                version INTEGER NOT NULL,
                description TEXT,
                script TEXT,
                checksum TEXT,
                installed_by TEXT,
                installed_on TEXT,
                execution_time_ms INTEGER,
                success INTEGER NOT NULL DEFAULT 1
            )"
        }
        DbKind::MySql => {
            "CREATE TABLE IF NOT EXISTS flyway_schema_history (
                installed_rank BIGINT NOT NULL AUTO_INCREMENT,
                version BIGINT NOT NULL,
                description TEXT,
                script TEXT,
                checksum TEXT,
                installed_by TEXT,
                installed_on TEXT,
                execution_time_ms BIGINT,
                success BIGINT NOT NULL DEFAULT 1,
                PRIMARY KEY (installed_rank)
            )"
        }
        DbKind::Postgres => {
            "CREATE TABLE IF NOT EXISTS flyway_schema_history (
                installed_rank BIGSERIAL PRIMARY KEY,
                version BIGINT NOT NULL,
                description TEXT,
                script TEXT,
                checksum TEXT,
                installed_by TEXT,
                installed_on TEXT,
                execution_time_ms BIGINT,
                success BIGINT NOT NULL DEFAULT 1
            )"
        }
    }
}

/// 当前执行者标识，写进历史表的 `installed_by`。
fn installed_by() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "management-backend".to_string())
}

/// 读取历史表中已执行的迁移记录。
async fn load_applied(ds: &DataSource) -> Result<Vec<AppliedMigration>, AppError> {
    let sql = ds.sql(
        "SELECT version, description, script, checksum FROM flyway_schema_history ORDER BY installed_rank ASC",
    );
    let rows = sqlx::query(&sql).fetch_all(&ds.pool).await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        result.push(AppliedMigration {
            version: row.try_get("version")?,
            description: row
                .try_get::<Option<String>, _>("description")?
                .unwrap_or_default(),
            script: row
                .try_get::<Option<String>, _>("script")?
                .unwrap_or_default(),
            checksum: row
                .try_get::<Option<String>, _>("checksum")?
                .unwrap_or_default(),
        });
    }
    Ok(result)
}

/// 对某个数据源执行迁移。
///
/// 做什么：建历史表 → 读历史 → 算计划 → 逐个执行待执行脚本（每个脚本一个事务）→ 写历史。
/// 为什么返回值而不是直接退出：main.rs 需要根据结果决定是否启动服务；
///   集成测试也要靠它断言「第二次启动不会重复执行」。
pub async fn run_migrations(ds: &DataSource) -> Result<MigrationReport, AppError> {
    // 1) 历史表可能还不存在（首次启动），先建出来。
    let ddl = history_table_ddl(ds.kind);
    sqlx::query(ds.sql(ddl).as_str())
        .execute(&ds.pool)
        .await
        .map_err(|e| AppError::Internal(format!("创建迁移历史表失败：{e}")))?;

    // 2) 读历史 + 扫脚本，算出计划。
    let scripts = scan_scripts(&ds.migrations_dir)?;
    let applied = load_applied(ds).await?;
    let plan = plan_migrations(&scripts, &applied)?;

    let mut report = MigrationReport::default();
    for item in plan {
        match item.action {
            MigrationAction::Skip => {
                tracing::info!(
                    datasource = %ds.name,
                    script = %item.script.file_name,
                    "迁移已执行过，跳过"
                );
                report.skipped.push(item.script.file_name);
            }
            MigrationAction::Apply => {
                apply_script(ds, &item.script).await?;
                tracing::info!(
                    datasource = %ds.name,
                    script = %item.script.file_name,
                    version = item.script.version,
                    "迁移执行完成"
                );
                report.applied.push(item.script.file_name);
            }
        }
    }
    Ok(report)
}

/// 执行单个迁移脚本（独立事务 + 写历史）。
///
/// 做什么：开事务 → 逐条执行脚本里的 SQL → 插入历史记录 → 提交。
/// 为什么每个脚本一个事务：脚本中途失败时，数据库会回滚到执行这个脚本之前的状态，
///   不会出现「建了一半表」的中间态；历史记录也不会被写进去。
async fn apply_script(ds: &DataSource, script: &MigrationScript) -> Result<(), AppError> {
    let started = Instant::now();
    let mut tx = ds.pool.begin().await.map_err(|e| {
        AppError::Internal(format!("开启迁移事务失败（{}）：{e}", script.file_name))
    })?;

    for statement in split_statements(&script.sql) {
        if let Err(e) = sqlx::query(&statement).execute(&mut *tx).await {
            // 出错时主动回滚（tx drop 时也会回滚，这里显式回滚让错误更早暴露）。
            let _ = tx.rollback().await;
            return Err(AppError::Internal(format!(
                "迁移脚本 {} 执行失败：{e}\nSQL: {}",
                script.file_name, statement
            )));
        }
    }

    let duration_ms = started.elapsed().as_millis() as i64;
    let insert_sql = ds.sql(
        "INSERT INTO flyway_schema_history (version, description, script, checksum, installed_by, installed_on, execution_time_ms, success) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    );
    let insert_result = sqlx::query(&insert_sql)
        .bind(script.version)
        .bind(script.description.clone())
        .bind(script.file_name.clone())
        .bind(script.checksum.clone())
        .bind(installed_by())
        .bind(now_string())
        .bind(duration_ms)
        .bind(1i64)
        .execute(&mut *tx)
        .await;

    if let Err(e) = insert_result {
        let _ = tx.rollback().await;
        return Err(AppError::Internal(format!(
            "写入迁移历史失败（{}）：{e}",
            script.file_name
        )));
    }

    tx.commit().await.map_err(|e| {
        AppError::Internal(format!("提交迁移事务失败（{}）：{e}", script.file_name))
    })?;
    Ok(())
}

/// 当前时间，格式 `YYYY-MM-DD HH:MM:SS`（契约规定的时间文本格式）。
pub fn now_string() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    // 测试函数名用中文描述行为，其中含 BOM / SQL / DDL 等大写缩写，
    // 这里放宽命名规范检查，避免编译告警。
    #![allow(non_snake_case)]

    use super::*;

    #[test]
    fn 解析脚本文件名() {
        assert_eq!(
            parse_script_name("V1__init_schema.sql").unwrap(),
            (1, "init_schema".to_string())
        );
        assert_eq!(
            parse_script_name("V12__add_index.sql").unwrap(),
            (12, "add_index".to_string())
        );
        // 命名不规范必须报错
        assert!(parse_script_name("V1_init.sql").is_err());
        assert!(parse_script_name("1__init.sql").is_err());
        assert!(parse_script_name("Vx__init.sql").is_err());
    }

    #[test]
    fn 校验和忽略BOM与换行差异() {
        let unix = "CREATE TABLE a (id INTEGER);\nCREATE TABLE b (id INTEGER);\n";
        let windows = "CREATE TABLE a (id INTEGER);\r\nCREATE TABLE b (id INTEGER);\r\n";
        let with_bom = "\u{feff}CREATE TABLE a (id INTEGER);\nCREATE TABLE b (id INTEGER);\n";
        let checksum = compute_checksum(unix);
        assert_eq!(checksum.len(), 64);
        assert_eq!(compute_checksum(windows), checksum);
        assert_eq!(compute_checksum(with_bom), checksum);
        // 内容不同 → 校验和必须不同
        assert_ne!(compute_checksum("SELECT 1;"), checksum);
    }

    #[test]
    fn 切分SQL语句() {
        let sql = "-- 建表\nCREATE TABLE a (id INTEGER);\nCREATE TABLE b (name TEXT DEFAULT 'a;b');\n/* 注释 ; */\nINSERT INTO a VALUES (1);";
        let statements = split_statements(sql);
        assert_eq!(statements.len(), 3);
        assert!(statements[0].contains("CREATE TABLE a"));
        assert!(statements[1].contains("'a;b'"));
        assert!(statements[2].contains("INSERT INTO a"));
    }

    fn script(version: i64, name: &str, content: &str) -> MigrationScript {
        MigrationScript {
            version,
            description: name.to_string(),
            file_name: format!("V{version}__{name}.sql"),
            checksum: compute_checksum(content),
            sql: content.to_string(),
        }
    }

    #[test]
    fn 计划_已执行且校验和一致则跳过() {
        let s1 = script(1, "init", "SELECT 1;");
        let s2 = script(2, "data", "SELECT 2;");
        let applied = vec![AppliedMigration {
            version: 1,
            description: "init".into(),
            script: "V1__init.sql".into(),
            checksum: s1.checksum.clone(),
        }];
        let plan = plan_migrations(&[s1, s2], &applied).unwrap();
        assert_eq!(plan.len(), 2);
        assert_eq!(plan[0].action, MigrationAction::Skip);
        assert_eq!(plan[1].action, MigrationAction::Apply);
    }

    #[test]
    fn 计划_校验和不一致必须报错() {
        let s1 = script(1, "init", "SELECT 1;");
        let applied = vec![AppliedMigration {
            version: 1,
            description: "init".into(),
            script: "V1__init.sql".into(),
            checksum: "deadbeef".into(),
        }];
        let err = plan_migrations(&[s1], &applied).unwrap_err();
        assert!(err.to_string().contains("迁移校验失败"));
    }

    #[test]
    fn 计划_历史里有本地没有的脚本报错() {
        let applied = vec![AppliedMigration {
            version: 9,
            description: "ghost".into(),
            script: "V9__ghost.sql".into(),
            checksum: "x".into(),
        }];
        let err = plan_migrations(&[], &applied).unwrap_err();
        assert!(err.to_string().contains("已执行过"));
    }

    #[test]
    fn 历史表DDL按引擎分支() {
        assert!(history_table_ddl(DbKind::Sqlite).contains("AUTOINCREMENT"));
        assert!(history_table_ddl(DbKind::MySql).contains("AUTO_INCREMENT"));
        assert!(history_table_ddl(DbKind::Postgres).contains("BIGSERIAL"));
    }
}
