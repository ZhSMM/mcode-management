-- ============================================================================
-- V1__init_schema.sql —— 主数据源（primary / SQLite）初始表结构
--
-- 【本文件做什么】
--   创建系统管理需要的全部业务表：部门、用户、角色、用户角色关联、菜单、
--   角色菜单关联、字典类型、字典数据项、参数配置。
--
-- 【初学者须知】
--   1. 表结构由「迁移脚本」管理，不要手工改表；改结构要新增 V3__xxx.sql。
--   2. 约定（与后端代码一一对应）：
--      - 主键统一 `id INTEGER PRIMARY KEY`（SQLite 自增）；
--      - 布尔用 INTEGER 0/1 存（status / visible / keep_alive ...）；
--      - 时间统一 TEXT，格式 `YYYY-MM-DD HH:MM:SS`；
--      - 关联表用「联合主键 (a_id, b_id)」而不是额外自增 id。
--   3. 本文件是「纯 SQL」，后端不内置建表语句，全部靠迁移器执行。
-- ============================================================================

-- ---------------------------------------------------------------------------
-- 部门表：树形结构，parent_id = 0 表示根部门
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_dept (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    parent_id   INTEGER NOT NULL DEFAULT 0,
    dept_name   TEXT    NOT NULL,
    dept_code   TEXT,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    status      INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT,
    updated_at  TEXT
);

-- ---------------------------------------------------------------------------
-- 用户表：password_hash 存 Argon2id 的 PHC 字符串，永不返回给前端
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_user (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    username      TEXT    NOT NULL UNIQUE,
    password_hash TEXT    NOT NULL,
    nickname      TEXT,
    email         TEXT,
    phone         TEXT,
    avatar        TEXT,
    dept_id       INTEGER,
    status        INTEGER NOT NULL DEFAULT 1,
    remark        TEXT,
    last_login_at TEXT,
    created_at    TEXT,
    updated_at    TEXT
);

-- ---------------------------------------------------------------------------
-- 角色表：role_code 是给程序用的标识（admin / operator）
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_role (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    role_code  TEXT    NOT NULL UNIQUE,
    role_name  TEXT    NOT NULL,
    status     INTEGER NOT NULL DEFAULT 1,
    remark     TEXT,
    created_at TEXT,
    updated_at TEXT
);

-- ---------------------------------------------------------------------------
-- 用户-角色关联表（多对多），联合主键
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_user_role (
    user_id INTEGER NOT NULL,
    role_id INTEGER NOT NULL,
    PRIMARY KEY (user_id, role_id)
);

-- ---------------------------------------------------------------------------
-- 菜单表：菜单与权限的唯一来源
--   menu_type: M=目录 C=菜单 F=按钮
--   按钮（F）的 permission 字段就是权限码，例如 system:user:create
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_menu (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    parent_id   INTEGER NOT NULL DEFAULT 0,
    menu_name   TEXT    NOT NULL,
    menu_type   TEXT    NOT NULL,
    path        TEXT,
    component   TEXT,
    redirect    TEXT,
    icon        TEXT,
    permission  TEXT,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    visible     INTEGER NOT NULL DEFAULT 1,
    keep_alive  INTEGER NOT NULL DEFAULT 1,
    always_show INTEGER NOT NULL DEFAULT 0,
    status      INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT,
    updated_at  TEXT
);

-- ---------------------------------------------------------------------------
-- 角色-菜单关联表（多对多）：决定角色能看到哪些菜单、能用哪些按钮
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_role_menu (
    role_id INTEGER NOT NULL,
    menu_id INTEGER NOT NULL,
    PRIMARY KEY (role_id, menu_id)
);

-- ---------------------------------------------------------------------------
-- 字典类型表：例如「用户状态」
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_dict_type (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    dict_name   TEXT    NOT NULL,
    dict_type   TEXT    NOT NULL UNIQUE,
    status      INTEGER NOT NULL DEFAULT 1,
    remark      TEXT,
    created_at  TEXT,
    updated_at  TEXT
);

-- ---------------------------------------------------------------------------
-- 字典数据项表：某个字典类型下的具体键值对
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_dict_item (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    dict_type   TEXT    NOT NULL,
    label       TEXT    NOT NULL,
    value       TEXT    NOT NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    status      INTEGER NOT NULL DEFAULT 1,
    remark      TEXT,
    created_at  TEXT,
    updated_at  TEXT
);

-- ---------------------------------------------------------------------------
-- 参数配置表：键值对形式的运行时配置
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS sys_config (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    config_key   TEXT    NOT NULL UNIQUE,
    config_value TEXT,
    config_name  TEXT,
    remark       TEXT,
    created_at   TEXT,
    updated_at   TEXT
);

-- ---------------------------------------------------------------------------
-- 常用查询索引（关键字搜索、关联表查询）
-- ---------------------------------------------------------------------------
CREATE INDEX IF NOT EXISTS idx_sys_user_username ON sys_user (username);
CREATE INDEX IF NOT EXISTS idx_sys_user_dept    ON sys_user (dept_id);
CREATE INDEX IF NOT EXISTS idx_sys_menu_parent  ON sys_menu (parent_id);
CREATE INDEX IF NOT EXISTS idx_sys_dict_item_type ON sys_dict_item (dict_type);
