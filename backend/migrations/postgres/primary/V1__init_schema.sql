-- ============================================================================
-- V1__init_schema.sql —— 主数据源（primary / PostgreSQL）初始表结构
--
-- 【与 SQLite 版本的差异（跨引擎兼容要点）】
--   1. 主键：SQLite 的 `INTEGER PRIMARY KEY AUTOINCREMENT`
--      → PostgreSQL 的 `BIGSERIAL PRIMARY KEY`；
--   2. 整数列统一用 **BIGINT**（int8），与后端 `try_get::<i64>()` 对齐；
--   3. `value` 列用双引号包起来（PostgreSQL 里它是关键字，引用后仍是小写列名）；
--   4. 布尔仍然用 INTEGER 0/1 存，保持三种引擎行为一致；
--   5. 时间用 TEXT 存 `YYYY-MM-DD HH:MM:SS`，不用 timestamp，避免时区歧义。
--
-- 【注意】本脚本**未在真实 PostgreSQL 服务器上实测**，仅按 SQL 标准编写。
-- ============================================================================

CREATE TABLE IF NOT EXISTS sys_dept (
    id          BIGSERIAL    PRIMARY KEY,
    parent_id   BIGINT       NOT NULL DEFAULT 0,
    dept_name   VARCHAR(64)  NOT NULL,
    dept_code   VARCHAR(64),
    sort_order  BIGINT       NOT NULL DEFAULT 0,
    status      BIGINT       NOT NULL DEFAULT 1,
    created_at  VARCHAR(32),
    updated_at  VARCHAR(32)
);

CREATE TABLE IF NOT EXISTS sys_user (
    id            BIGSERIAL     PRIMARY KEY,
    username      VARCHAR(64)   NOT NULL UNIQUE,
    password_hash VARCHAR(255)  NOT NULL,
    nickname      VARCHAR(64),
    email         VARCHAR(128),
    phone         VARCHAR(32),
    avatar        VARCHAR(255),
    dept_id       BIGINT,
    status        BIGINT        NOT NULL DEFAULT 1,
    remark        VARCHAR(512),
    last_login_at VARCHAR(32),
    created_at    VARCHAR(32),
    updated_at    VARCHAR(32)
);

CREATE TABLE IF NOT EXISTS sys_role (
    id         BIGSERIAL    PRIMARY KEY,
    role_code  VARCHAR(64)  NOT NULL UNIQUE,
    role_name  VARCHAR(64)  NOT NULL,
    status     BIGINT       NOT NULL DEFAULT 1,
    remark     VARCHAR(512),
    created_at VARCHAR(32),
    updated_at VARCHAR(32)
);

CREATE TABLE IF NOT EXISTS sys_user_role (
    user_id BIGINT NOT NULL,
    role_id BIGINT NOT NULL,
    PRIMARY KEY (user_id, role_id)
);

CREATE TABLE IF NOT EXISTS sys_menu (
    id          BIGSERIAL     PRIMARY KEY,
    parent_id   BIGINT        NOT NULL DEFAULT 0,
    menu_name   VARCHAR(64)   NOT NULL,
    menu_type   VARCHAR(8)    NOT NULL,
    path        VARCHAR(255),
    component   VARCHAR(255),
    redirect    VARCHAR(255),
    icon        VARCHAR(64),
    permission  VARCHAR(128),
    sort_order  BIGINT        NOT NULL DEFAULT 0,
    visible     BIGINT        NOT NULL DEFAULT 1,
    keep_alive  BIGINT        NOT NULL DEFAULT 1,
    always_show BIGINT        NOT NULL DEFAULT 0,
    status      BIGINT        NOT NULL DEFAULT 1,
    created_at  VARCHAR(32),
    updated_at  VARCHAR(32)
);

CREATE TABLE IF NOT EXISTS sys_role_menu (
    role_id BIGINT NOT NULL,
    menu_id BIGINT NOT NULL,
    PRIMARY KEY (role_id, menu_id)
);

CREATE TABLE IF NOT EXISTS sys_dict_type (
    id         BIGSERIAL    PRIMARY KEY,
    dict_name  VARCHAR(64)  NOT NULL,
    dict_type  VARCHAR(64)  NOT NULL UNIQUE,
    status     BIGINT       NOT NULL DEFAULT 1,
    remark     VARCHAR(512),
    created_at VARCHAR(32),
    updated_at VARCHAR(32)
);

CREATE TABLE IF NOT EXISTS sys_dict_item (
    id         BIGSERIAL    PRIMARY KEY,
    dict_type  VARCHAR(64)  NOT NULL,
    label      VARCHAR(64)  NOT NULL,
    "value"    VARCHAR(64)  NOT NULL,
    sort_order BIGINT       NOT NULL DEFAULT 0,
    status     BIGINT       NOT NULL DEFAULT 1,
    remark     VARCHAR(512),
    created_at VARCHAR(32),
    updated_at VARCHAR(32)
);

CREATE TABLE IF NOT EXISTS sys_config (
    id           BIGSERIAL     PRIMARY KEY,
    config_key   VARCHAR(128) NOT NULL UNIQUE,
    config_value VARCHAR(512),
    config_name  VARCHAR(128),
    remark       VARCHAR(512),
    created_at   VARCHAR(32),
    updated_at   VARCHAR(32)
);

CREATE INDEX IF NOT EXISTS idx_sys_user_username ON sys_user (username);
CREATE INDEX IF NOT EXISTS idx_sys_user_dept    ON sys_user (dept_id);
CREATE INDEX IF NOT EXISTS idx_sys_menu_parent  ON sys_menu (parent_id);
CREATE INDEX IF NOT EXISTS idx_sys_dict_item_type ON sys_dict_item (dict_type);
