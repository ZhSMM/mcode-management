-- ============================================================================
-- V1__init_operation_log.sql —— 分析数据源（analytics / SQLite）操作日志表
--
-- 【本文件做什么】
--   只建一张表：operation_log。它故意放在**另一个数据库文件**里，
--   用来演示「多数据源」：业务表在 primary，操作日志在 analytics，
--   两者各自有独立的迁移历史（flyway_schema_history 表互不影响）。
--
-- 【初学者须知】
--   1. params 字段存的是「请求参数摘要」（JSON 字符串），
--      写日志前后端已经把 password / token 等敏感字段替换成 ***。
--   2. success 用 INTEGER 0/1 存，与其它表保持一致。
--   3. 时间同样是 TEXT，格式 `YYYY-MM-DD HH:MM:SS`。
-- ============================================================================

CREATE TABLE IF NOT EXISTS operation_log (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    username     TEXT,
    module       TEXT,
    action       TEXT,
    method       TEXT,
    path         TEXT,
    ip           TEXT,
    params       TEXT,
    success      INTEGER NOT NULL DEFAULT 1,
    duration_ms  INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT
);

CREATE INDEX IF NOT EXISTS idx_operation_log_created ON operation_log (created_at);
CREATE INDEX IF NOT EXISTS idx_operation_log_user    ON operation_log (username);
