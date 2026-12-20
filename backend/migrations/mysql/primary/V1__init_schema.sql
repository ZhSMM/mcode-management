-- ============================================================================
-- V1__init_schema.sql —— 主数据源（primary / MySQL）初始表结构
--
-- 【与 SQLite 版本的差异（跨引擎兼容要点）】
--   1. 主键：SQLite 的 `INTEGER PRIMARY KEY AUTOINCREMENT`
--      → MySQL 的 `BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY`；
--   2. 整数列统一用 **BIGINT**（有符号），因为后端用 `try_get::<i64>()` 读取，
--      MySQL 的 INT 是 4 字节会导致类型不匹配；
--   3. 列名全部加反引号，避免与 MySQL 保留字冲突（例如 `value`）；
--   4. 布尔仍然用 INTEGER 0/1（MySQL 的 TINYINT(1) 在不同驱动下语义不一致）。
--
-- 【注意】本脚本**未在真实 MySQL 服务器上实测**，仅按 SQL 标准与 MySQL 8 语法编写。
-- ============================================================================

CREATE TABLE IF NOT EXISTS `sys_dept` (
    `id`         BIGINT       NOT NULL AUTO_INCREMENT,
    `parent_id`  BIGINT       NOT NULL DEFAULT 0,
    `dept_name`  VARCHAR(64)  NOT NULL,
    `dept_code`  VARCHAR(64)  DEFAULT NULL,
    `sort_order` BIGINT       NOT NULL DEFAULT 0,
    `status`     BIGINT       NOT NULL DEFAULT 1,
    `created_at` VARCHAR(32)  DEFAULT NULL,
    `updated_at` VARCHAR(32)  DEFAULT NULL,
    PRIMARY KEY (`id`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_user` (
    `id`            BIGINT       NOT NULL AUTO_INCREMENT,
    `username`      VARCHAR(64)  NOT NULL,
    `password_hash` VARCHAR(255) NOT NULL,
    `nickname`      VARCHAR(64)  DEFAULT NULL,
    `email`         VARCHAR(128) DEFAULT NULL,
    `phone`         VARCHAR(32)  DEFAULT NULL,
    `avatar`        VARCHAR(255) DEFAULT NULL,
    `dept_id`       BIGINT       DEFAULT NULL,
    `status`        BIGINT       NOT NULL DEFAULT 1,
    `remark`        VARCHAR(512) DEFAULT NULL,
    `last_login_at` VARCHAR(32)  DEFAULT NULL,
    `created_at`    VARCHAR(32)  DEFAULT NULL,
    `updated_at`    VARCHAR(32)  DEFAULT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uk_sys_user_username` (`username`),
    KEY `idx_sys_user_dept` (`dept_id`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_role` (
    `id`         BIGINT       NOT NULL AUTO_INCREMENT,
    `role_code`  VARCHAR(64)  NOT NULL,
    `role_name`  VARCHAR(64)  NOT NULL,
    `status`     BIGINT       NOT NULL DEFAULT 1,
    `remark`     VARCHAR(512) DEFAULT NULL,
    `created_at` VARCHAR(32)  DEFAULT NULL,
    `updated_at` VARCHAR(32)  DEFAULT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uk_sys_role_code` (`role_code`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_user_role` (
    `user_id` BIGINT NOT NULL,
    `role_id` BIGINT NOT NULL,
    PRIMARY KEY (`user_id`, `role_id`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_menu` (
    `id`          BIGINT       NOT NULL AUTO_INCREMENT,
    `parent_id`   BIGINT       NOT NULL DEFAULT 0,
    `menu_name`   VARCHAR(64)  NOT NULL,
    `menu_type`   VARCHAR(8)   NOT NULL,
    `path`        VARCHAR(255) DEFAULT NULL,
    `component`   VARCHAR(255) DEFAULT NULL,
    `redirect`    VARCHAR(255) DEFAULT NULL,
    `icon`        VARCHAR(64)  DEFAULT NULL,
    `permission`  VARCHAR(128) DEFAULT NULL,
    `sort_order`  BIGINT       NOT NULL DEFAULT 0,
    `visible`     BIGINT       NOT NULL DEFAULT 1,
    `keep_alive`  BIGINT       NOT NULL DEFAULT 1,
    `always_show` BIGINT       NOT NULL DEFAULT 0,
    `status`      BIGINT       NOT NULL DEFAULT 1,
    `created_at`  VARCHAR(32)  DEFAULT NULL,
    `updated_at`  VARCHAR(32)  DEFAULT NULL,
    PRIMARY KEY (`id`),
    KEY `idx_sys_menu_parent` (`parent_id`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_role_menu` (
    `role_id` BIGINT NOT NULL,
    `menu_id` BIGINT NOT NULL,
    PRIMARY KEY (`role_id`, `menu_id`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_dict_type` (
    `id`         BIGINT       NOT NULL AUTO_INCREMENT,
    `dict_name`  VARCHAR(64)  NOT NULL,
    `dict_type`  VARCHAR(64)  NOT NULL,
    `status`     BIGINT       NOT NULL DEFAULT 1,
    `remark`     VARCHAR(512) DEFAULT NULL,
    `created_at` VARCHAR(32)  DEFAULT NULL,
    `updated_at` VARCHAR(32)  DEFAULT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uk_sys_dict_type_code` (`dict_type`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_dict_item` (
    `id`         BIGINT       NOT NULL AUTO_INCREMENT,
    `dict_type`  VARCHAR(64)  NOT NULL,
    `label`      VARCHAR(64)  NOT NULL,
    `value`      VARCHAR(64)  NOT NULL,
    `sort_order` BIGINT       NOT NULL DEFAULT 0,
    `status`     BIGINT       NOT NULL DEFAULT 1,
    `remark`     VARCHAR(512) DEFAULT NULL,
    `created_at` VARCHAR(32)  DEFAULT NULL,
    `updated_at` VARCHAR(32)  DEFAULT NULL,
    PRIMARY KEY (`id`),
    KEY `idx_sys_dict_item_type` (`dict_type`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE IF NOT EXISTS `sys_config` (
    `id`           BIGINT       NOT NULL AUTO_INCREMENT,
    `config_key`   VARCHAR(128) NOT NULL,
    `config_value` VARCHAR(512) DEFAULT NULL,
    `config_name`  VARCHAR(128) DEFAULT NULL,
    `remark`       VARCHAR(512) DEFAULT NULL,
    `created_at`   VARCHAR(32)  DEFAULT NULL,
    `updated_at`   VARCHAR(32)  DEFAULT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uk_sys_config_key` (`config_key`)
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;
