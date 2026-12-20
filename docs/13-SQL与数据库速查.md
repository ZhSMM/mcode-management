# 13 · SQL 与数据库速查手册

> **在架构中的位置**：本手册是整个项目的**数据层说明书**。项目的业务数据最终都落在
> 两个 SQLite 文件里（`backend/data/primary.db` 与 `backend/data/analytics.db`），
> 表结构由「自研 Flyway 风格迁移器」在服务启动前自动创建与升级，
> 数据访问由 SQLx 0.8 的**运行时查询**完成。本手册讲清三件事：
> **① 数据库里到底有哪些表、它们怎么关联；② 手写 SQL 时该用什么语法；③ 想改表结构该怎么走流程。**
>
> **初学者先看这里**：如果你完全没写过 SQL，请先读第 1 章（数据库全貌）和第 5 章（迁移器），
> 再回头啃第 2 章（SQL 基础）。第 3 章（SQLite 专章）和第 4 章（SQLx 写法）是「本项目特有」的坑，
> 别的教程里学不到。**Rust 语言基础、Axum、Tokio、serde、JWT、Argon2 由 `docs/12` 负责，本手册不重复。**
>
> **用到的 API / 关键概念**：`sqlx::query` / `row.try_get` / `AnyPool` / `QueryBuilder`、
> `SELECT` / `JOIN` / `GROUP BY` / `窗口函数` / `CTE`、`INTEGER PRIMARY KEY AUTOINCREMENT` / `rowid`、
> `PRAGMA` / `WAL` / `busy_timeout` / `SQLite 亲和性`、
> `SHA-256 checksum` / `flyway_schema_history` / `版本号升序` / `每脚本独立事务`、
> `?` 与 `$1` 占位符 / `rewrite_placeholders` / `SQL 注入` / `参数绑定`、
> `EXPLAIN QUERY PLAN` / `索引` / `N+1 查询` / `深分页`。

---

## 0. 30 秒速览

### 0.1 一次请求的数据流向

```text
HTTP 请求
   │
   ▼
routes/       解析请求、组装响应
   │
   ▼
service/      业务规则（可能同时碰多个数据源）
   │
   ▼
repository/   ★ 这里写 SQL（全是 ? 占位符 + .bind()）
   │
   ├──► primary 数据源   → backend/data/primary.db    （业务表）
   └──► analytics 数据源 → backend/data/analytics.db  （操作日志表）
```

### 0.2 三条「先记住」的规则

| 规则 | 出处 | 为什么 |
| --- | --- | --- |
| **SQL 一律写 `?` 占位符，值一律用 `.bind()` 传** | `CONTRACT.md` 第 10 节 | 防 SQL 注入 + 一套 SQL 跑三种数据库 |
| **改表结构只能新增 `V{新版本号}__描述.sql`，绝不改旧脚本** | `backend/src/db/migrate.rs:314` | 旧脚本改了 checksum 会对不上，服务拒绝启动 |
| **布尔存 INTEGER 0/1，时间存 TEXT `YYYY-MM-DD HH:MM:SS`** | `backend/src/db/pool.rs:11` | 三种引擎行为一致，跨引擎读取不用做类型转换 |

---

## 1. 本项目的数据库全貌

### 1.1 为什么是两个数据库？

本项目配置了**两个独立的数据源**（`backend/config/datasources.toml:21`）：

| 数据源名 | 引擎 | 文件 | 放什么 | 迁移目录 |
| --- | --- | --- | --- | --- |
| `primary` | SQLite | `backend/data/primary.db` | 部门、用户、角色、菜单、字典、参数 | `backend/migrations/sqlite/primary/` |
| `analytics` | SQLite | `backend/data/analytics.db` | 操作日志 `operation_log` | `backend/migrations/sqlite/analytics/` |

**为什么要拆成两个库？** 三个理由，都很实际：

1. **演示跨数据源读写**。
   `backend/src/service/screen.rs:117` 的大屏逻辑里，一次请求会先从 `analytics` 取操作日志统计，
   再从 `primary` 取用户总数，最后把两组数据拼成一份响应。
   `backend/src/middleware/operation_log.rs:92` 的日志中间件，每次接口调用结束后往 `analytics` 写一行。
   这两处就是「一个请求跨两个库」的真实例子。
2. **隔离写入压力**。
   操作日志是**每个请求都写**的高频写入，而用户管理是低频业务操作。
   放在一个库里时，日志写入会跟业务写入抢 SQLite 的写锁（SQLite 全库只能有一个写者，见第 3.7 节）；
   分开之后，日志库被写满也不会影响业务库可用性。
3. **各自的迁移历史互不干扰**。
   `primary` 的 `flyway_schema_history` 里是 V1/V2/V3，`analytics` 里只有 V1。
   升级 `primary` 的表结构不会让 `analytics` 的版本号错位。

> ⚠️ 注意：`primary` 与 `analytics` 之间**不能 JOIN**。
> 它们是两个独立的 SQLite 文件，跨库 JOIN 在 SQLite 里要靠 `ATTACH`（而 SQLx 的 `Any` 驱动不提供这个能力），
> 在 MySQL/Postgres 里则必须用「同实例跨库查询」或干脆做成两张表。
> 本项目采用的做法是：**在 Rust 里聚合**——先各自查，再在内存里合并（`backend/src/service/screen.rs:123`）。

### 1.2 表清单

| 表名 | 用途 | 数据源 | 关键字段 |
| --- | --- | --- | --- |
| `sys_dept` | 部门（树形） | `primary` | `id` PK、`parent_id`（0=根）、`dept_name`、`sort_order`、`status` |
| `sys_user` | 用户 | `primary` | `id` PK、`username` UNIQUE、`password_hash`、`dept_id`、`status` |
| `sys_role` | 角色 | `primary` | `id` PK、`role_code` UNIQUE、`role_name`、`status` |
| `sys_user_role` | 用户↔角色（多对多） | `primary` | `user_id` + `role_id` 联合主键 |
| `sys_menu` | 菜单 / 权限（唯一来源） | `primary` | `id` PK、`parent_id`、`menu_type`（M/C/F）、`permission`、`sort_order` |
| `sys_role_menu` | 角色↔菜单（多对多） | `primary` | `role_id` + `menu_id` 联合主键 |
| `sys_dict_type` | 字典类型 | `primary` | `id` PK、`dict_name`、`dict_type` UNIQUE、`status` |
| `sys_dict_item` | 字典数据项 | `primary` | `id` PK、`dict_type`、`label`、`value`、`sort_order` |
| `sys_config` | 参数配置（键值对） | `primary` | `id` PK、`config_key` UNIQUE、`config_value`、`config_name` |
| `operation_log` | 操作日志 | **`analytics`** | `id` PK、`username`、`module`、`action`、`method`、`path`、`success`、`duration_ms` |
| `flyway_schema_history` | 迁移历史（每个数据源各一张） | 各自 | `installed_rank` PK、`version`、`checksum`、`success` |

> `flyway_schema_history` 不是业务表，是迁移器自己创建的，
> 建表语句见 `backend/src/db/migrate.rs:337` 的 `history_table_ddl(kind)`。

### 1.3 库与表的关系图

```text
┌──────────────────── 配置层 ────────────────────┐
│  backend/config/datasources.toml                │
│    default = "primary"                          │
│    [primary]   [analytics]                      │
└──────────────────────┬──────────────────────────┘
                       │ config::load_datasources()  backend/src/config.rs:130
                       ▼
┌──────────────────── 注册表层 ──────────────────┐
│  DataSourceRegistry  (backend/src/db/pool.rs:116)│
│    default: "primary"                            │
│    sources: HashMap<String, DataSource>          │
│      ├─ "primary"   → AnyPool + migrations_dir   │
│      └─ "analytics" → AnyPool + migrations_dir   │
└──────────┬───────────────────────────┬─────────┘
           │                           │
           ▼                           ▼
┌──────────────────────┐   ┌──────────────────────────┐
│ primary.db           │   │ analytics.db              │
│  ├ sys_dept          │   │  └ operation_log         │
│  ├ sys_user          │   │                          │
│  ├ sys_role          │   │                          │
│  ├ sys_user_role     │   │                          │
│  ├ sys_menu          │   │                          │
│  ├ sys_role_menu     │   │                          │
│  ├ sys_dict_type     │   │                          │
│  ├ sys_dict_item     │   │                          │
│  ├ sys_config        │   │                          │
│  └ flyway_schema_    │   │  └ flyway_schema_history │
│     history          │   │                          │
└──────────────────────┘   └──────────────────────────┘
```

### 1.4 完整 ER 关系

```text
                        ┌─────────────┐
                        │  sys_dept   │
                        │ id (PK)     │
                        │ parent_id   │──┐ 0 = 根部门
                        │ dept_name   │  │ 自引用形成树
                        └─────────────┘  │
                                           │ LEFT JOIN
                        ┌─────────────┐  │
                        │  sys_user   │◄─┘
                        │ id (PK)     │
                        │ username UQ │
                        │ password_   │
                        │   hash      │
                        │ dept_id  FK │
                        │ status      │
                        └──────┬──────┘
                               │ 1
                               │
                               │ N
                    ┌──────────────────────┐
                    │    sys_user_role     │  联合主键 (user_id, role_id)
                    │ user_id  ───────────┼──► sys_user.id
                    │ role_id  ───────────┼──► sys_role.id
                    └──────────────────────┘
                               │ N
                               │
                               │ 1
                        ┌─────────────┐
                        │  sys_role   │
                        │ id (PK)     │
                        │ role_code UQ│
                        │ role_name   │
                        └──────┬──────┘
                               │ 1
                               │
                               │ N
                    ┌──────────────────────┐
                    │    sys_role_menu     │  联合主键 (role_id, menu_id)
                    │ role_id ─────────────┼──► sys_role.id
                    │ menu_id ─────────────┼──► sys_menu.id
                    └──────────────────────┘
                               │ N
                               │
                               │ 1
                        ┌─────────────┐
                        │  sys_menu   │  parent_id 自引用（目录树）
                        │ id (PK)     │
                        │ parent_id   │
                        │ menu_type   │  M=目录 C=菜单 F=按钮
                        │ permission  │  ← F 类型时就是权限码
                        │ sort_order  │
                        │ status      │
                        └─────────────┘

        ┌──────────────┐  dict_type 编码  ┌──────────────┐
        │ sys_dict_type│◄────────────────┤ sys_dict_item│
        │ id (PK)      │   （弱关联：     │ id (PK)      │
        │ dict_type UQ │    靠字符串连接） │ dict_type    │
        └──────────────┘                 │ label / value│
                                         └──────────────┘
        ┌──────────────┐
        │  sys_config  │  （独立表，不与其它表关联）
        │ config_key UQ│
        └──────────────┘
```

### 1.5 菜单与权限的多对多怎么落地？

这是本项目最核心的设计，**必须理解**，否则看不懂权限代码。

**核心思想**：菜单和权限**不是两张表，是同一张表 `sys_menu`**。

`sys_menu.menu_type` 有三种取值（见 `CONTRACT.md` 第 4.5 节）：

| `menu_type` | 含义 | 例子 | 会不会出现在左侧菜单里 |
| --- | --- | --- | --- |
| `M` | 目录（只有壳，里面装子菜单） | 「系统管理」 | 会 |
| `C` | 菜单（真正的页面） | 「用户管理」 | 会 |
| `F` | **按钮**（页面里的一个操作） | 「用户新增」 | **不会**，但它的 `permission` 会进权限码数组 |

所以：

- 「角色能看到哪些页面」= 角色关联的全部 `M` / `C`；
- 「角色能用哪些按钮」= 角色关联的全部 `F` 的 `permission` 字段。

**多对多落在两张中间表**：

```text
sys_user  ──(N:N via sys_user_role)──  sys_role
                                          │
                                          │ (N:N via sys_role_menu)
                                          ▼
                                      sys_menu
```

**真实的查询链路**（`backend/src/repository/user.rs:309`）：

```sql
SELECT DISTINCT m.permission FROM sys_menu m
INNER JOIN sys_role_menu rm ON rm.menu_id = m.id
INNER JOIN sys_user_role ur ON ur.role_id = rm.role_id
WHERE ur.user_id = ? AND m.status = 1 AND m.permission IS NOT NULL AND m.permission <> ''
```

翻译成人话：**用户 → 他的角色 → 角色授权的菜单 → 菜单上的权限码**，四步三张关联表串起来。

> **为什么过滤 `m.status = 1`**：菜单被停用后就不该继续授予权限。
> **为什么用 `DISTINCT`**：一个用户可能有多个角色，多个角色可能授权了同一个按钮权限码，去重。
> **为什么排除 `permission IS NOT NULL AND permission <> ''`**：`M`/`C` 类型菜单的 `permission` 可能是 `NULL` 或空串（V2 种子里「系统管理」目录就是 `NULL`），
> 它们不是权限码，不能塞进 `permissions` 数组。

**路由树只取 M/C**（`backend/src/service/menu.rs:115` 的 `build_route_tree` 里
`.filter(|menu| menu.menu_type == "M" || menu.menu_type == "C")` 把 `F` 过滤掉了），
所以「用户新增」这种按钮不会变成一条路由——集成测试 `backend/tests/api_test.rs:369` 专门断言了这一点。

### 1.6 `V1__init_schema.sql` 逐字段讲解

源文件：`backend/migrations/sqlite/primary/V1__init_schema.sql`

#### 1.6.1 `sys_dept` 部门表（第 21–30 行）

```sql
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
```

| 字段 | 类型 | 做什么 + 为什么 |
| --- | --- | --- |
| `id` | INTEGER PK AUTOINCREMENT | 主键。`AUTOINCREMENT` 保证 id 永不复用（详见第 3.2 节） |
| `parent_id` | INTEGER NOT NULL DEFAULT 0 | 父部门 id。**用 0 表示根部门**而不是 NULL——这样「非空 + 单表自引用」的写法在三种引擎里最省事 |
| `dept_name` | TEXT NOT NULL | 部门名称，界面上显示 |
| `dept_code` | TEXT | 部门编码（如 `HQ`/`RD`/`QA`），给外部系统对接用，可空 |
| `sort_order` | INTEGER NOT NULL DEFAULT 0 | 同级排序号，**小的在前**。查询时 `ORDER BY sort_order ASC, id ASC`（`backend/src/repository/dept.rs:56`） |
| `status` | INTEGER NOT NULL DEFAULT 1 | 1=启用 0=停用。存整数不是布尔，为了跨引擎一致 |
| `created_at` / `updated_at` | TEXT | 时间戳，TEXT 格式 `YYYY-MM-DD HH:MM:SS` |

#### 1.6.2 `sys_user` 用户表（第 35–49 行）

```sql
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
```

| 字段 | 类型 | 做什么 + 为什么 |
| --- | --- | --- |
| `username` | TEXT NOT NULL **UNIQUE** | 登录账号。UNIQUE 由数据库兜底，避免并发下重名——应用层查一次再插的做法在并发下会漏 |
| `password_hash` | TEXT NOT NULL | Argon2id 哈希（PHC 字符串 `$argon2id$v=19$m=19456,t=2,p=1$盐$哈希`）。**明文密码永不存库、永不返回前端**（集成测试 `backend/tests/api_test.rs:266` 断言响应里不含 `argon2`） |
| `nickname` | TEXT | 昵称，界面显示用，可空 |
| `email` / `phone` / `avatar` | TEXT | 联系方式与头像地址，可空 |
| `dept_id` | INTEGER | 所属部门 id。**没有声明 FOREIGN KEY**——见第 1.7 节的说明 |
| `status` | INTEGER NOT NULL DEFAULT 1 | 1=启用 0=停用。停用账号登录会被拒（`backend/tests/api_test.rs:296`） |
| `last_login_at` | TEXT | 最后登录时间。登录成功后由 `touch_last_login` 更新（`backend/src/repository/user.rs:277`） |

#### 1.6.3 `sys_role` 角色表（第 54–62 行）

| 字段 | 做什么 + 为什么 |
| --- | --- |
| `role_code` TEXT NOT NULL UNIQUE | 角色标识（`admin` / `operator`），**给程序用**，前端判断 `v-role="'admin'"` 就靠它 |
| `role_name` TEXT NOT NULL | 角色名称（`超级管理员`），**给人看** |
| `status` / `remark` / `created_at` / `updated_at` | 同上 |

> 区分 `role_code` 与 `role_name` 是本项目的固定套路：`sys_menu.menu_name` / `permission`、
> `sys_dict_item.label` / `value`、`sys_config.config_name` / `config_key` 都是同一模式——
> **一个给人看，一个给程序看**。

#### 1.6.4 `sys_user_role` 用户-角色关联表（第 67–71 行）

```sql
CREATE TABLE IF NOT EXISTS sys_user_role (
    user_id INTEGER NOT NULL,
    role_id INTEGER NOT NULL,
    PRIMARY KEY (user_id, role_id)
);
```

**为什么关联表不额外加一个 `id` 自增列？**

因为关联表的价值全在「这一对关系存在与否」，行本身没有独立身份。
用**联合主键 `(user_id, role_id)`** 一次性解决三件事：

1. **天然去重**：同一个用户不可能被重复关联同一个角色（插入会报主键冲突）；
2. **天然索引**：查「用户 1 有哪些角色」时，走 `sys_user_role` 的主键索引前缀；
3. **语义清晰**：`PRIMARY KEY (user_id, role_id)` 一眼就知道这是多对多中间表。

> ⚠️ 踩坑：**联合主键 + 自增 id 是两种不同风格**，别混用。
> 本项目所有关联表统一用联合主键（`CONTRACT.md` 第 4.4 / 4.6 节明确写了）。

#### 1.6.5 `sys_menu` 菜单/权限表（第 78–95 行）

| 字段 | 做什么 + 为什么 |
| --- | --- |
| `parent_id` | 父菜单 id，0=顶级。**自引用**形成目录树 |
| `menu_name` | 菜单名（目录/菜单/按钮统称菜单） |
| `menu_type` | `M`=目录 `C`=菜单 `F`=按钮，**权限体系的开关就在这一个字段** |
| `path` | 路由地址。目录以 `/` 开头，子菜单用相对路径（如 `user`），按钮为 `NULL` |
| `component` | 前端组件路径（`views/system/user/index`），目录固定 `Layout`，按钮为 `NULL` |
| `redirect` | 重定向地址（如「系统管理」→ `/system/user`） |
| `icon` | Element Plus 图标组件名（`User` / `Setting` / `Monitor`） |
| `permission` | **权限码**，如 `system:user:create`。F 类型必填；M/C 类型可为 `NULL` |
| `sort_order` | 同级排序号 |
| `visible` | 1=显示在侧边栏 0=隐藏（**路由仍然注册**，只是不显示） |
| `keep_alive` | 1=组件缓存 0=不缓存（前端 `<KeepAlive>` 行为） |
| `always_show` | 1=只有一个子菜单时也显示父级 0=自动折叠 |
| `status` | 1=启用 0=停用，**停用的菜单不返回给前端**（`list_enabled_menus` 只取 `status = 1`） |

#### 1.6.6 `sys_role_menu` 角色-菜单关联表（第 100–104 行）

```sql
CREATE TABLE IF NOT EXISTS sys_role_menu (
    role_id INTEGER NOT NULL,
    menu_id INTEGER NOT NULL,
    PRIMARY KEY (role_id, menu_id)
);
```

**这张表就是「角色能看什么、能点什么」的全部真相。**
`backend/src/repository/role.rs:216` 的 `replace_role_menus` 是「先删后插」的覆盖式授权：

```rust
let delete_sql = ds.sql("DELETE FROM sys_role_menu WHERE role_id = ?");
let insert_sql = ds.sql("INSERT INTO sys_role_menu (role_id, menu_id) VALUES (?, ?)");
// 在同一个事务里先删后插
```

> **为什么必须在一个事务里？** 如果先删完、插一半失败，这个角色就会「一个菜单都没授权」，
> 而用户界面上的勾选状态还显示着旧值——数据与界面不一致，排查起来非常痛苦。
> 事务保证「要么全换成功，要么保持原样」。

#### 1.6.7 `sys_dict_type` / `sys_dict_item` 字典（第 109–132 行）

字典分两层：

- **类型**（`sys_dict_type`）：一个分组，如「用户状态」，用 `dict_type` 编码（如 `sys_user_status`）唯一标识；
- **数据项**（`sys_dict_item`）：分组下的具体键值对，如「正常 = 1」「停用 = 0」。

**两者靠 `dict_type` 这个字符串连接，不是靠 id。**

> **为什么不用外键 id？** 因为前端下拉框只需要「按类型编码取启用中的项」
> （`backend/src/repository/dict.rs:299`：`WHERE dict_type = ? AND status = 1`）。
> 用编码做关联键，前端直接传 `sys_user_status` 就行，不需要先查一次类型表拿到 id。
> 代价是「改名要同步改数据项」——所以 `dict_type` 上有 UNIQUE 约束，且改名属于低频操作。

#### 1.6.8 `sys_config` 参数配置表（第 137–145 行）

最简单的一张表：键值对。

| 字段 | 做什么 + 为什么 |
| --- | --- |
| `config_key` TEXT NOT NULL UNIQUE | 参数名，如 `sys.index.title`。UNIQUE 保证不会有两个同名参数 |
| `config_value` | 参数值，**统一存 TEXT**（`10`、`logo.png` 都是字符串） |
| `config_name` | 参数显示名，如「首页标题」 |

#### 1.6.9 索引（第 150–153 行）

```sql
CREATE INDEX IF NOT EXISTS idx_sys_user_username ON sys_user (username);
CREATE INDEX IF NOT EXISTS idx_sys_user_dept    ON sys_user (dept_id);
CREATE INDEX IF NOT EXISTS idx_sys_menu_parent  ON sys_menu (parent_id);
CREATE INDEX IF NOT EXISTS idx_sys_dict_item_type ON sys_dict_item (dict_type);
```

四条索引，对应四类高频查询：

| 索引 | 服务于哪类查询 |
| --- | --- |
| `idx_sys_user_username` | 按账号查用户（登录）、`username LIKE '%x%'` |
| `idx_sys_user_dept` | 按部门筛用户（`u.dept_id = ?`） |
| `idx_sys_menu_parent` | 查某菜单的子节点（`WHERE parent_id = ?`） |
| `idx_sys_dict_item_type` | 按类型取字典项（`WHERE dict_type = ?`） |

`analytics` 库也建了两条（`backend/migrations/sqlite/analytics/V1__init_operation_log.sql:30`）：
`idx_operation_log_created`（按时间查最近日志）与 `idx_operation_log_user`（按操作人查）。

### 1.7 全项目统一的存储约定

| 概念 | 存法 | 为什么 |
| --- | --- | --- |
| 布尔 | `INTEGER` `0` / `1` | MySQL 的 `TINYINT(1)` 在不同驱动下语义不一致；统一成整数最稳 |
| 时间 | `TEXT` `YYYY-MM-DD HH:MM:SS` | 三引擎一致、无时区歧义、字典序 == 时间序（所以能直接 `ORDER BY created_at`） |
| 主键 | `INTEGER PRIMARY KEY`（SQLite）/ `BIGINT`（MySQL/Postgres） | 后端统一用 `try_get::<i64, _>()` 读，MySQL 的 `INT`（4 字节）类型不匹配 |
| 关联表 | 联合主键，无自增 id | 见第 1.6.4 节 |
| 外键 | **不声明** `FOREIGN KEY` 约束 | 跨引擎写外键约束语法各不相同；且本项目所有删除都在 Rust 层显式处理（删角色时先删 `sys_role_menu`，见 `backend/src/repository/role.rs:190`）。SQLite 默认也**不开**外键强制（见第 3.4 节） |

---

## 2. SQL 基础速查

> 本章所有示例都可以直接拿去 `sqlite3` 里跑。表名、字段名全部来自
> `backend/migrations/sqlite/primary/V1__init_schema.sql` 与 `CONTRACT.md` 第 4 节。

### 2.1 SELECT 子句顺序

**是什么**：查数据的标准骨架。**逻辑上**按下面的顺序理解，**物理上**由数据库自行优化。

```sql
SELECT   要哪些列
FROM     从哪张表
JOIN     关联哪张表
WHERE    筛掉哪些行
GROUP BY 怎么分组
HAVING   筛掉哪些组
ORDER BY 怎么排序
LIMIT    取几条
OFFSET   跳过几条
```

**本项目真实用法**（`backend/src/repository/user.rs:117`）：

```sql
SELECT u.id, u.username, ..., d.dept_name AS dept_name
FROM sys_user u LEFT JOIN sys_dept d ON d.id = u.dept_id
WHERE (? = '' OR u.username LIKE ? OR u.nickname LIKE ?)
  AND (? = -1 OR u.status = ?)
  AND (? = 0 OR u.dept_id = ?)
ORDER BY u.id ASC LIMIT ? OFFSET ?
```

**什么时候用 / 什么时候别用**：这是查询的通用骨架，写查询时**按这个顺序回忆**就不会忘 clauses。

> ⚠️ 踩坑：`ORDER BY` 里可以出现 `SELECT` 没选的列，但 `SELECT` 里出现的表达式在 `ORDER BY` 中必须写全。
> 另外 `LIMIT` / `OFFSET` 在 **MySQL 里必须放在最后**（后面不能再跟别的 clause，除非用子查询包一层）。

### 2.2 WHERE 常用条件

**是什么**：对**行**（不是组）的筛选条件。

| 条件 | 语法 | 本项目例子 |
| --- | --- | --- |
| 等于 / 不等于 | `= ` / `<>` 或 `!=` | `WHERE u.status = 1` |
| 大小比较 | `>` `>=` `<` `<=` | `WHERE id > 100` |
| 范围 | `BETWEEN a AND b`（**含两端**） | `WHERE sort_order BETWEEN 1 AND 10` |
| 集合 | `IN (v1, v2, ...)` | `WHERE menu_type IN ('M', 'C')` |
| 模糊 | `LIKE '%关键字%'` | `WHERE u.nickname LIKE '%张%'` |
| 空值 | `IS NULL` / `IS NOT NULL` | `WHERE d.dept_name IS NOT NULL` |

**本项目真实用法**（`backend/src/repository/user.rs:93`）：

```sql
SELECT COUNT(*) FROM sys_user u LEFT JOIN sys_dept d ON d.id = u.dept_id
WHERE (? = '' OR u.username LIKE ? OR u.nickname LIKE ?)
  AND (? = -1 OR u.status = ?)
  AND (? = 0 OR u.dept_id = ?)
```

这里有个**非常值得学的手法**：**哨兵值（sentinel）技巧**。
- 关键字为空 → 传 `''`，`? = ''` 成立 → 整个 `OR` 分支为真 → 不按关键字筛；
- 状态为「全部」→ 传 `-1`，`? = -1` 成立 → 不按状态筛；
- 部门为「全部」→ 传 `0`，`? = 0` 成立 → 不按部门筛。

**为什么这么写？** 因为 SQL 语句的结构在**执行前**就确定了。
如果用 Rust 拼字符串来决定「加不加 `AND status = ?`」，就变成了字符串拼接 SQL——
容易拼错、容易出注入、也让 SQL 无法复用。
哨兵值技巧让**一条固定的 SQL** 覆盖「筛选 / 不筛选」两种情况。

> ⚠️ 踩坑：**`IS NULL` 不能写成 `= NULL`**。
> `= NULL` 永远不成立（NULL 参与任何比较的结果都是 UNKNOWN），
> 必须是 `IS NULL` / `IS NOT NULL`。

### 2.3 LIKE 与通配符

**是什么**：`LIKE` 做字符串模糊匹配，模式里用两个通配符。

| 通配符 | 含义 | 例子 | 匹配结果 |
| --- | --- | --- | --- |
| `%` | **任意长度**的字符（含 0 个） | `'%张%'` | `张三`、`小张`、`张` |
| `_` | **恰好一个**字符 | `'张_'` | `张三` ✅，`小张三` ❌ |

**本项目真实用法**（`backend/src/models/common.rs:67`）：

```rust
/// 生成 SQL `LIKE` 用的模糊匹配串：`%关键词%`。
pub fn like_pattern(keyword: &str) -> String {
    format!("%{keyword}%")
}
```

**为什么在 Rust 里拼 `%` 而不是用 SQL 的 `CONCAT`？**
因为 MySQL 用 `CONCAT(a, b)`、SQLite 用 `a || b`、Postgres 两种都支持——
在 SQL 里写会不兼容。在 Rust 里拼好再当参数传，三种数据库通用。

**大小写敏感性对照表**（**这是最容易踩的跨引擎坑**）：

| 引擎 | `LIKE` 默认大小写敏感？ | 不区分大小写的写法 |
| --- | --- | --- |
| **SQLite** | ❌ **不敏感**（内置 `LIKE` 对 ASCII 不敏感） | 默认就是 |
| **MySQL** | ⚠️ **取决于排序规则（collation）**：`_ci` 后缀（`utf8mb4_general_ci`、`utf8mb4_0900_ai_ci`）不敏感；`_bin` / `_cs` 后缀敏感 | `LOWER(col) LIKE LOWER(?)` |
| **PostgreSQL** | ✅ **敏感**（`LIKE` 永远区分大小写） | `ILIKE`（或 `LOWER()` 包裹） |

**本项目的实际影响**：本项目只跑 SQLite（`backend/config/datasources.toml` 里两个数据源都是 `kind = "sqlite"`），
所以「搜 `admin` 能搜到 `Admin`」在当前是成立的。
**但如果哪天把 `primary` 换成 Postgres，同一条搜索 SQL 的行为会变**——这正是契约要求「跨引擎兼容」时必须盯住的地方。

> ⚠️ 踩坑 1：`%` 开头的 `LIKE`（前导通配符）**用不上索引**，数据量大时会退化成全表扫描。
> 本项目的关键字搜索正是这种写法，用户量上千之后就会明显变慢（见第 7.3 节）。
>
> ⚠️ 踩坑 2：如果用户输入里本身带 `%` 或 `_`，会被当成通配符。
> 严格做法是在 Rust 里转义（`\%` / `\_`），但本项目**没有做**转义——
> 属于「已知可接受」的简化，因为搜索只是过滤条件，不会造成数据损坏。

### 2.4 聚合函数

**是什么**：把**多行**压成**一个值**的函数。

| 函数 | 含义 | 忽略 NULL 吗 |
| --- | --- | --- |
| `COUNT(*)` | 行数 | — |
| `COUNT(列)` | 该列**非 NULL** 的行数 | ✅ 忽略 NULL |
| `SUM(列)` | 求和 | ✅ |
| `AVG(列)` | 平均值 | ✅ |
| `MIN(列)` / `MAX(列)` | 最小 / 最大 | ✅ |

**`COUNT(*)` vs `COUNT(列)` 的差别**：

```sql
-- 假设 sys_user 里 nickname 有 NULL
SELECT COUNT(*)        FROM sys_user;  -- 所有行，例如 10
SELECT COUNT(nickname) FROM sys_user;  -- nickname 非空的行，例如 8
SELECT COUNT(dept_id)  FROM sys_user;  -- dept_id 非空的行，例如 6
```

**本项目真实用法**（`backend/src/repository/user.rs:113`）：

```rust
let row = sqlx::query(&sql).bind(keyword)... .fetch_one(&ds.pool).await?;
Ok(row.try_get::<i64, _>(0)?)
```

SQL 是 `SELECT COUNT(*) ...`，**永远用 `COUNT(*)`**，因为「有多少条记录」这个问题跟某列是不是 NULL 无关。

> ⚠️ 踩坑：**`AVG()` / `SUM()` 的返回类型跨引擎不一致**。
> MySQL 的 `SUM` 返回 `DECIMAL`、Postgres 的 `AVG` 返回 `NUMERIC`，
> 用 SQLx 的 `Any` 驱动读出来时类型映射会出问题。
> 本项目为此**刻意不用 SQL 的 `AVG()`**，改成「取一批原始值在 Rust 里自己算」
> （`backend/src/repository/screen.rs:75` 的 `recent_durations` + `backend/src/service/screen.rs:123`）。
> 这是本项目「跨引擎兼容」的一条实战经验。

### 2.5 GROUP BY 与 HAVING

**是什么**：

- `GROUP BY`：把行**按某些列的值分组**，每组变成一行；
- `HAVING`：筛选**组**（分组之后才能用）。

**`WHERE` 与 `HAVING` 的区别**（必考）：

| | `WHERE` | `HAVING` |
| --- | --- | --- |
| 筛的是 | **行** | **组** |
| 执行时机 | 分组**之前** | 分组**之后** |
| 能不能用聚合函数 | ❌ 不能 | ✅ 能 |
| 能用没在 `GROUP BY` 里的列吗 | ✅ 能 | ❌ 不能 |

**本项目真实用法**（`backend/src/repository/screen.rs:41`）：

```sql
SELECT module, COUNT(*) AS cnt FROM operation_log
WHERE module IS NOT NULL
GROUP BY module
ORDER BY cnt DESC LIMIT ?
```

- `WHERE module IS NOT NULL` 筛的是**行**（去掉模块为空的脏数据）；
- `GROUP BY module` 把相同模块的行归成一组，每组算一个 `COUNT(*)`；
- `ORDER BY cnt DESC` 按请求数倒序——「模块排行」；
- `LIMIT ?` 只取前 N 名。

另一个例子（`backend/src/repository/screen.rs:88`）：

```sql
SELECT module, MAX(created_at) AS last_time FROM operation_log
WHERE module IS NOT NULL GROUP BY module
```

同一个模块的多行日志，取**最后一次**出现的时间——这就是「服务状态列表的活跃度」。

> ⚠️ 踩坑：`HAVING COUNT(*) > 10` 里的 `COUNT(*)` 必须出现在 `HAVING` 中；
> 写成 `WHERE COUNT(*) > 10` 会直接报语法错误。

### 2.6 ORDER BY 与 NULL 的排序行为

**是什么**：`ORDER BY` 排序。`ASC` 升序（默认），`DESC` 降序。

**多列排序**：从左到右依次比较，前一列相同时才看下一列。

**本项目真实用法**（`backend/src/repository/dict.rs:270`）：

```sql
ORDER BY dict_type ASC, sort_order ASC, id ASC
```

读作「先按字典类型分组排，同类型内按 `sort_order` 排，`sort_order` 也相同再按 id 排」。
最后的 `id ASC` 是**兜底**，保证排序结果**稳定**（不然同 `sort_order` 的行顺序可能每次查询都不一样，翻页会串行）。

**NULL 的排序行为**（三引擎不一样，必须记住）：

| 引擎 | `ORDER BY col ASC` | `ORDER BY col DESC` | 显式控制 |
| --- | --- | --- | --- |
| SQLite | NULL **在最前** | NULL 在最后 | `NULLS FIRST` / `NULLS LAST`（3.30+） |
| MySQL | NULL **在最前**（NULL 被当成最小值） | NULL 在最后 | `ORDER BY col IS NULL, col`（常用技巧） |
| PostgreSQL | NULL **在最后**（NULL 被当成最大值） | NULL 在最前 | `NULLS FIRST` / `NULLS LAST`（原生支持） |

> ⚠️ 踩坑：同一条 `ORDER BY created_at ASC`，SQLite 和 Postgres 的 NULL 位置**正好相反**。
> 本项目的时间列 `created_at` 允许为 NULL（种子数据里 `last_login_at` 就是 `NULL`），
> 如果以后要迁到 Postgres，列表的「置空行」位置会变。**需要稳定行为时，请显式写 `NULLS LAST`**（Postgres/SQLite 3.30+），
> 或用 `ORDER BY col IS NULL, col` 这种三引擎通吃的写法。

### 2.7 LIMIT / OFFSET 分页

**是什么**：`LIMIT n` 取 n 条，`OFFSET m` 先跳过 m 条。

**本项目真实用法**（`backend/src/repository/user.rs:123`）：

```sql
ORDER BY u.id ASC LIMIT ? OFFSET ?
```

对应的 Rust 侧（`backend/src/models/common.rs:37` 的宏）：

```rust
pub fn offset(&self) -> i64 {
    (self.page.max(1) - 1) * self.page_size.max(1)  // 第 1 页 → 0，第 2 页 → 10
}
pub fn limit(&self) -> i64 {
    self.page_size.clamp(1, 200)  // 强制夹在 1..=200，防止前端传 pageSize=1000000
}
```

**三引擎写法对照**：

| 引擎 | 标准写法 | 另一种写法 | 本项目用哪种 |
| --- | --- | --- | --- |
| SQLite | `LIMIT ? OFFSET ?` | `LIMIT ?, ?`（**偏移在前**） | `LIMIT ? OFFSET ?` |
| MySQL | `LIMIT ? OFFSET ?` | `LIMIT ?, ?`（偏移在前） | `LIMIT ? OFFSET ?` |
| PostgreSQL | `LIMIT ? OFFSET ?` | ❌ 不支持 `LIMIT off, cnt` | `LIMIT ? OFFSET ?` |

> ✅ `LIMIT ? OFFSET ?`（**LIMIT 在前、OFFSET 在后**）是**三引擎都支持**的唯一安全写法，本项目统一用它。

**深分页为什么慢？**

`OFFSET 100000` 的语义是「**从头扫描 100000 行，然后扔掉**」。
数据库并没有「跳过」的能力，它必须真的把前 10 万行读出来、排序、丢掉。
而且如果排序字段没索引，每翻一页都要**全量排序**一次。

**解法：键集分页（keyset / seek pagination）**，用「上一页最后一个 id」代替 OFFSET：

```sql
-- 传统（深分页慢）
SELECT * FROM sys_user ORDER BY id ASC LIMIT 10 OFFSET 100000;
-- 键集分页（始终只扫描 10 行）
SELECT * FROM sys_user WHERE id > 100000 ORDER BY id ASC LIMIT 10;
```

> ⚠️ 代价：键集分页**跳不到任意页码**（没法「第 87 页」按钮直接跳转）。
> 本项目目前用的是传统 OFFSET 分页，因为管理后台的数据量在几千行级别，够用。
> 等真到了百万行再换。

### 2.8 JOIN

**是什么**：把多张表的行横向拼在一起。

| 类型 | 语义 | 结果 |
| --- | --- | --- |
| `INNER JOIN` | 只保留两边都匹配上的行 | 取交集 |
| `LEFT JOIN` | 保留左表全部行，右表匹配不上就补 NULL | 取左表全集 |
| `RIGHT JOIN` | 保留右表全部行 | 取右表全集 |
| `FULL JOIN` | 两边都保留 | 取并集 |

**本项目真实用法 1：`LEFT JOIN` 拿部门名**（`backend/src/repository/user.rs:85`）：

```sql
SELECT u.id, u.username, ..., d.dept_name AS dept_name
FROM sys_user u LEFT JOIN sys_dept d ON d.id = u.dept_id
```

**为什么必须用 `LEFT JOIN` 而不是 `INNER JOIN`？**
因为 `sys_user.dept_id` **可以是 NULL**（用户可以不挂部门）。
用 `INNER JOIN` 的话，「没部门的用户」会**整行消失**——列表里少人，是很典型的线上事故。
`LEFT JOIN` 保证用户一个不少，没部门的那个 `dept_name` 为 NULL。

**LEFT JOIN 的 NULL 补位**——这就是上面那句的直观含义：

```text
sys_user                     sys_dept
┌────┬──────────┬────────┐   ┌────┬──────────┐
│ id │ username │ dept_id│   │ id │ dept_name│
├────┼──────────┼────────┤   ├────┼──────────┤
│  1 │ admin    │    1   │──►│  1 │ 总公司   │   dept_name = "总公司"
│  2 │ zhangsan │    2   │──►│  2 │ 研发部   │   dept_name = "研发部"
│  3 │ lisi     │  NULL  │   └────┴──────────┘
└────┴──────────┴────────┘        ↑ 匹配不上，dept_name = NULL
```

Rust 侧对应地把 `dept_name` 映射成 `Option<String>`（`backend/src/repository/user.rs:73`）：

```rust
dept_name: row.try_get::<Option<String>, _>("dept_name")?,
```

> ⚠️ 踩坑：**`LEFT JOIN` 之后，对右表的列做 `WHERE` 条件会把 `LEFT JOIN` 退化成 `INNER JOIN`**。
> 例如 `WHERE d.dept_name = '研发部'` 会把 `dept_name IS NULL` 的行全部过滤掉。
> 想保留 NULL 行，条件要写成 `WHERE d.dept_name IS NULL OR d.dept_name = '研发部'`，
> 或者把条件挪进 `ON` 子句里。

**本项目真实用法 2：`INNER JOIN` 串权限链**（`backend/src/repository/user.rs:313`）：

```sql
SELECT DISTINCT m.permission FROM sys_menu m
INNER JOIN sys_role_menu rm ON rm.menu_id = m.id
INNER JOIN sys_user_role ur ON ur.role_id = rm.role_id
WHERE ur.user_id = ? AND m.status = 1
```

这里用 `INNER JOIN` 是**正确的**：没有角色就没有权限，查不出行是预期行为。

### 2.9 子查询、IN 与 EXISTS

**是什么**：三种「把一个查询套进另一个查询」的方式。

**子查询（标量子查询）**：括号里返回**一个值**。

**本项目真实用法**（`backend/src/repository/role.rs:82`）：

```sql
SELECT r.id, r.role_code, r.role_name, r.status, r.remark, r.created_at,
       (SELECT COUNT(*) FROM sys_user_role ur WHERE ur.role_id = r.id) AS user_count
FROM sys_role r
WHERE ...
ORDER BY r.id ASC LIMIT ? OFFSET ?
```

翻译：**每个角色一行，顺带算出「有几个用户挂在这个角色上」**。
`user_count` 是一个**相关子查询**（子查询里引用了外层的 `r.id`）。

> 这也解释了 Rust 侧为什么要 `unwrap_or(0)` 兜底（`backend/src/repository/role.rs:48`）：
> 只有「角色列表」这条 SQL 才带 `user_count` 这一列，其他查询（按 id 查、按 code 查）没有它，
> 所以映射时必须处理「这一列不存在」的情况。

**`IN`**：判断值是否在某个集合里。

```sql
WHERE menu_type IN ('M', 'C')
WHERE dept_id IN (SELECT dept_id FROM sys_user WHERE status = 1)
```

**`EXISTS`**：判断「子查询有没有返回行」。

```sql
SELECT u.id, u.username FROM sys_user u
WHERE EXISTS (SELECT 1 FROM sys_user_role ur WHERE ur.user_id = u.id);
```

**`IN` vs `EXISTS` 的关键差别：`EXISTS` 会提前短路。**

- `EXISTS`：一旦子查询**找到第一行**就停，不再继续查；
- `IN`：通常要把子查询的结果**全部算出来**，再逐个比较。

所以「判断存在性」用 `EXISTS` 更快、语义也更清楚。

> ⚠️ 踩坑 1：**`NOT IN` 遇到 NULL 会返回空结果集**。
> `WHERE x NOT IN (1, 2, NULL)` 永远不成立，因为 `x <> NULL` 的结果是 UNKNOWN。
> `NOT EXISTS` 没有这个问题。
>
> ⚠️ 踩坑 2：`IN` 后面跟**一长串字面量**时，数据库可能每次都重新求值集合。
> 列表很长时改用 `JOIN` 或 `EXISTS`。

### 2.10 CTE（公用表表达式）

**是什么**：`WITH 名字 AS (查询) SELECT ...`，给一个子查询起个名字，让后面的 SQL 能引用它。

```sql
WITH enabled_menus AS (
    SELECT id, parent_id, menu_name, menu_type, permission, sort_order
    FROM sys_menu WHERE status = 1
)
SELECT * FROM enabled_menus WHERE menu_type = 'C' ORDER BY sort_order;
```

**什么时候用**：把一个复杂的中间结果「起个名字」，让主查询读起来像业务描述，而不是嵌套三层括号。

> 本项目**目前没有用 CTE**——现有 SQL 都不复杂。
> 但如果你要写「先算出每个用户的角色数，再筛出角色数 > 2 的用户」这种两段式查询，
> CTE 会让可读性明显提升。

### 2.11 窗口函数入门

**是什么**：在不把行折叠成组的前提下，给每一行算一个「基于整组」的排名或累计值。

**最常用的 `ROW_NUMBER()`**：

```sql
ROW_NUMBER() OVER (PARTITION BY 分组列 ORDER BY 排序列)
```

读作：「按 `分组列` 分成若干组，每组内部按 `排序列` 排序，然后从 1 开始给每行编号」。

**经典用途：每个模块取 TOP N**。

**本项目的真实做法**（不是窗口函数，而是 `GROUP BY` + `ORDER BY ... LIMIT`，`backend/src/repository/screen.rs:41`）：

```sql
SELECT module, COUNT(*) AS cnt FROM operation_log
WHERE module IS NOT NULL GROUP BY module ORDER BY cnt DESC LIMIT ?
```

> ✅ 这种「**先聚合再排序再 LIMIT**」的写法是**本项目实际用的**，
> 因为它三种引擎都支持、语义直白、性能也够好。
>
> 下面两种写法是「每个模块取 TOP 3」的**通用解法**，本项目未使用，供你扩展时参考：

**写法 A：`GROUP BY` + `LIMIT`（本项目用的，SQLite/MySQL/Postgres 都支持）**

```sql
SELECT module, COUNT(*) AS cnt FROM operation_log
GROUP BY module ORDER BY cnt DESC LIMIT 3;
-- 注意：这返回的是「全局 TOP 3 模块」，不是「每个模块的 TOP 3」
```

**写法 B：窗口函数（真正的「每组 TOP N」，SQLite 3.25+ / MySQL 8 / Postgres 都支持）**

```sql
WITH ranked AS (
    SELECT module,
           COUNT(*) AS cnt,
           ROW_NUMBER() OVER (PARTITION BY module ORDER BY COUNT(*) DESC) AS rn
    FROM operation_log
    GROUP BY module
)
SELECT module, cnt FROM ranked WHERE rn <= 3 ORDER BY module;
```

> ⚠️ 踩坑：窗口函数里的 `ORDER BY` **只影响窗口内的排名**，
> 想让最终结果也排序，必须**在外层再写一次** `ORDER BY`（就像上面那样）。

### 2.12 CASE WHEN（行转列 / 状态翻译）

**是什么**：条件表达式。

```sql
CASE
    WHEN 条件1 THEN 结果1
    WHEN 条件2 THEN 结果2
    ELSE 默认结果
END
```

**用途 1：状态翻译（把 0/1 翻成人话）**

```sql
SELECT u.id, u.username,
       CASE u.status WHEN 1 THEN '启用' ELSE '停用' END AS status_text
FROM sys_user u;
```

**用途 2：行转列（把多行聚合成一行多列）**：

```sql
SELECT
    COUNT(CASE WHEN u.status = 1 THEN 1 END) AS active_count,
    COUNT(CASE WHEN u.status = 0 THEN 1 END) AS disabled_count
FROM sys_user u;
```

**用途 3：把 `menu_type` 的 M/C/F 翻成中文**（本项目在 Rust 层做的，见 `backend/src/service/menu.rs`）：

```sql
CASE m.menu_type
    WHEN 'M' THEN '目录'
    WHEN 'C' THEN '菜单'
    WHEN 'F' THEN '按钮'
    ELSE '未知'
END AS menu_type_name
```

> ⚠️ 踩坑：`CASE` **没有分支匹配时返回 NULL**（不是空串）。
> Rust 侧要按 `Option<String>` 接。
>
> 本项目之所以在 Rust 层做状态翻译而不是在 SQL 里做，
> 是因为**翻译结果要给前端展示**，而 SQL 层的结果类型跨引擎更容易出岔子。

### 2.13 UNION 与 UNION ALL

| | `UNION` | `UNION ALL` |
| --- | --- | --- |
| 是否去重 | ✅ 去重 | ❌ 不去重 |
| 性能 | 慢（要排序/哈希去重） | 快 |
| 什么时候用 | 两批数据可能重叠 | 两批数据保证不重叠，或本来就想保留重复 |

```sql
-- 本项目「我的角色」与「全部角色」的合并思路（示意）
SELECT id, role_code FROM sys_role WHERE id = 1
UNION ALL
SELECT id, role_code FROM sys_role WHERE id = 2;
```

> 本项目**目前没有用 UNION**。如果你要做「管理员看全部、普通人只看自己的」这类合并查询，
> `UNION ALL` 是首选（前提是保证两批数据不重复）。

### 2.14 INSERT / UPDATE / DELETE

**是什么**：增删改。

```sql
-- INSERT
INSERT INTO sys_config (config_key, config_value, config_name, created_at, updated_at)
VALUES (?, ?, ?, ?, ?);

-- UPDATE
UPDATE sys_config SET config_value = ?, config_name = ?, updated_at = ? WHERE id = ?;

-- DELETE
DELETE FROM sys_config WHERE id = ?;
```

**本项目真实用法**（`backend/src/repository/config.rs:130`、`:158`、`:174`）。

**判断「有没有改到东西」**（`backend/src/repository/config.rs:169`）：

```rust
let result = sqlx::query(&sql).bind(...).execute(&ds.pool).await?;
Ok(result.rows_affected() > 0)
```

`rows_affected()` 是 SQLx 的标准方法：返回受影响行数。
`> 0` 说明命中了，`== 0` 说明「要改的行不存在」（接口应该回 404 而不是 200）。

> ⚠️⚠️ **踩坑（最重要的一条）：`UPDATE` / `DELETE` 不写 `WHERE` = 改全表！**
>
> ```sql
> UPDATE sys_user SET status = 0;              -- 把所有用户都停用！
> DELETE FROM sys_config;                      -- 清空所有参数！
> ```
>
> 这两行不会报错，会**安静地执行**，然后你的数据就没了。
> 本项目所有 `UPDATE`/`DELETE` **无一例外都带 `WHERE id = ?`**——
> 这是可以逐行验证的硬规矩。改 SQL 时请保持这个性质。

**INSERT 后拿自增主键**（`backend/src/db/pool.rs:430`）：

```rust
// SQLite: SELECT last_insert_rowid() AS id
// MySQL:  SELECT CAST(LAST_INSERT_ID() AS SIGNED) AS id
// Postgres: SELECT lastval() AS id
```

**为什么必须写在同一个事务里？**
`last_insert_rowid()` 是**连接级**的函数。如果 INSERT 和 SELECT 落在连接池里的**两条不同连接**上，
就会拿到**别的请求**刚插入的 id。把它们放进同一个事务就等于把这个连接固定住了
（`backend/src/repository/user.rs:201` 的 `insert_user` 就是这么做的）。

### 2.15 INSERT OR IGNORE / INSERT OR REPLACE 与 UPSERT

**是什么**：处理「插入时撞车」的几种策略。

| 写法 | 撞了怎么办 | 引擎 |
| --- | --- | --- |
| `INSERT OR IGNORE` | **跳过这一行**，不报错 | SQLite 特有 |
| `INSERT OR REPLACE` | **删掉旧行，插入新行**（新 id！） | SQLite 特有 |
| `INSERT ... ON CONFLICT DO NOTHING` | 跳过 | PostgreSQL / SQLite 3.24+ |
| `INSERT ... ON CONFLICT DO UPDATE SET ...` | 更新冲突的那几列 | PostgreSQL / SQLite 3.24+ |
| `INSERT IGNORE` | 跳过 | MySQL |
| `REPLACE INTO` | 删旧插新 | MySQL |
| `INSERT ... ON DUPLICATE KEY UPDATE` | 更新冲突的列 | MySQL |

**三引擎对照表**：

| 需求 | SQLite | MySQL | PostgreSQL |
| --- | --- | --- | --- |
| 冲突就跳过 | `INSERT OR IGNORE` | `INSERT IGNORE` | `ON CONFLICT DO NOTHING` |
| 冲突就更新 | `ON CONFLICT(...) DO UPDATE SET ...` | `ON DUPLICATE KEY UPDATE` | `ON CONFLICT(...) DO UPDATE SET ...` |
| 冲突就替换 | `INSERT OR REPLACE` | `REPLACE INTO` | 无直接对应（需 `DELETE` + `INSERT`） |

**本项目真实用法**：**没有使用任何一种**。
本项目的「关联表覆盖式授权」用的是「**先 DELETE 再 INSERT**」放在一个事务里
（`backend/src/repository/user.rs:347`、`backend/src/repository/role.rs:221`），
而不是 UPSERT。

> **为什么不用 UPSERT？** 因为「覆盖式授权」的语义是「以本次提交的列表为准」，
> 而 UPSERT 只会处理**冲突的那几行**，**不会删除**本次没提交的旧关联。
> 「先删后插」才真正实现「覆盖」。

> ⚠️ 踩坑：`INSERT OR REPLACE` 在 SQLite 里会**删除旧行并插入新行**，
> 新行会拿到**新的自增 id**。如果旧行被别的表引用着，就会产生悬空引用。
> 本项目关联表用了联合主键所以 id 不变，但业务表千万别乱用 `OR REPLACE`。

### 2.16 SQL 注入（必须理解）

**是什么**：把用户的输入**拼进 SQL 字符串**，导致用户能控制 SQL 的结构。

**反面例子（绝对不要这样写）**：

```rust
// ❌ 灾难：用户名直接拼进 SQL
let sql = format!("SELECT * FROM sys_user WHERE username = '{}'", username);
let rows = sqlx::query(&sql).fetch_all(&ds.pool).await?;
```

攻击者输入 `' OR '1'='1`，拼出来就是：

```sql
SELECT * FROM sys_user WHERE username = '' OR '1'='1'
```

→ 返回**所有用户**。更狠的输入还能 `DROP TABLE`。

**正确写法（参数绑定）**：

```rust
// ✅ SQL 结构固定，值走参数通道
let sql = ds.sql("SELECT id, username, nickname FROM sys_user WHERE username = ?");
let rows = sqlx::query(&sql)
    .bind(username)          // 值单独传给数据库，数据库自己转义
    .fetch_all(&ds.pool)
    .await?;
```

**为什么参数绑定就安全？**
因为 SQL 语句在**送到数据库之前**结构就已经定死了；
用户输入只是被当作**一个值**（哪怕里面带引号、带分号），
数据库会把它当成普通字符串处理，**永远不会变成 SQL 结构的一部分**。

**本项目的硬规矩**（`backend/src/repository/user.rs:2` 的文件头注释写得很清楚）：

> 所有 SQL 都写成「`?` 占位符 + bind 参数」的组合，**永远不要**用字符串拼接把用户输入塞进 SQL。

**本项目里唯一「拼接 SQL」的地方是安全的**：
`backend/src/repository/user.rs:118` 用 `format!` 拼的是**常量片段**：

```rust
let sql = ds.sql(&format!(
    "{USER_SELECT} \
     WHERE (? = '' OR u.username LIKE ? OR u.nickname LIKE ?) \
       AND (? = -1 OR u.status = ?) \
       AND (? = 0 OR u.dept_id = ?) \
     ORDER BY u.id ASC LIMIT ? OFFSET ?"
));
```

`USER_SELECT` 是**代码里的常量**（第 85 行），不含任何用户输入。
**拼接常量 ≠ 拼接用户输入**。

> ⚠️ 唯一的例外要特别小心：**`ORDER BY` 的列名、`LIMIT` 的数字、表的列名不能参数化**
> （`?` 只能绑「值」，不能绑「标识符」）。
> 如果真要动态排序列，正确做法是**白名单映射**：

> ```rust
> // ✅ 用白名单把「用户想按哪列排序」映射成固定字符串，绝不直接用用户输入
> let sort_column = match query.sort_by.as_deref() {
>     Some("name")  => "u.nickname",
>     Some("created") => "u.created_at",
>     _ => "u.id",
> };
> ```

---

## 3. SQLite 专章

> 本章讲的全是 SQLite 的「个性」。
> MySQL / PostgreSQL 是**强类型**数据库，SQLite 是**弱类型（动态类型）**数据库，
> 很多你在别的教程里学到的「常识」在这里不成立。

### 3.1 SQLite 的类型系统（动态类型 / 亲和性）

**是什么**：SQLite 的列只有 5 种「存储类别」：
`INTEGER`、`REAL`、`TEXT`、`BLOB`、`NULL`。

**关键概念：类型亲和性（type affinity）**。
列上写的类型**不是强约束**，只是给 SQLite 一个「建议」，
决定「往这一列塞进去的值要不要转换」。

| 列声明的类型 | 亲和性 | 存入 INTEGER 值时 | 存入 TEXT 值时 |
| --- | --- | --- | --- |
| `INTEGER` | INTEGER | 存成整数 | **尝试转成整数**（转不了就存文本） |
| `REAL` | REAL | 存成浮点 | 尝试转浮点 |
| `TEXT` | TEXT | **转成文本** | 原样存 |
| `BLOB` | BLOB（无亲和性） | 原样存 | 原样存 |
| `NUMERIC` | NUMERIC | 能转数字就转，否则存文本 | 同左 |
| 什么都不写 | BLOB（无亲和性） | 原样存 | 原样存 |

**与 MySQL / PostgreSQL 的根本差别**：

| | SQLite | MySQL / PostgreSQL |
| --- | --- | --- |
| 类型系统 | 动态类型（运行时决定） | **静态强类型**（建表时定死） |
| 往 `TEXT` 列塞 `123` | 存成字符串 `'123'` | MySQL 会转成数字（视列类型）；Postgres **直接报错** |
| 往 `INTEGER` 列塞 `'abc'` | 存成字符串 `'abc'`（转不了就不转） | **报错** |

**本项目的含义**：`sys_user.username` 是 `TEXT`，
所以 `.bind("123")` 和 `.bind(123)` 存进去的东西**不一样**：
前者是字符串 `'123'`，后者是文本 `'123'`（TEXT 亲和性把整数转成文本）。
这对 `WHERE username = ?` 没影响（因为绑的也是文本），
但如果你用 `WHERE id = ?` 而 id 列是 `INTEGER`，绑整数就对了。

> ⚠️ 踩坑：**`TEXT` 列按字符串比较**。
> 排序时 `'10' < '9'`（字典序）而不是数值序。
> 想按数值排，要么把列声明成 `INTEGER`，要么 `ORDER BY CAST(col AS INTEGER)`。

### 3.2 `INTEGER PRIMARY KEY AUTOINCREMENT` 与 `rowid`

**是什么**：SQLite 有个隐藏的整数主键叫 `rowid`。
`INTEGER PRIMARY KEY` 就是**声明「我的主键就是 rowid」**。

| 写法 | 行为 |
| --- | --- |
| `INTEGER PRIMARY KEY` | **rowid 的别名**。插入时不给 id 就自动取 `max(rowid)+1` |
| `INTEGER PRIMARY KEY AUTOINCREMENT` | 同上，但额外保证 **id 永不复用**（用一张 `sqlite_sequence` 表记住历史最大值） |
| `TEXT PRIMARY KEY` / `VARCHAR PRIMARY KEY` | **普通主键**，只是一个唯一索引，**不是** rowid 的别名 |

**为什么本项目主键用 `INTEGER` 而不是 UUID？** 四个理由：

1. **索引效率**：整数主键在 B-tree 里是**变长**的，UUID（36 字符文本）是**定长**。
   整数主键的索引更小、更快。
2. **磁盘省**：SQLite 每行都存 `rowid`，整数比文本省空间。
3. **天然有序**：`INTEGER PRIMARY KEY` 按 id 递增插入 = **追加写**，
   B-tree 不会频繁分裂；随机 UUID 会不断在树中间插入，导致页分裂、写放大。
4. **简单**：前端不用生成 id，插入后用 `last_insert_rowid()` 拿回来就行。

**为什么加 `AUTOINCREMENT`？**
因为默认情况下，删掉最大的那一行后，下次插入**会复用**这个 id。
对于有历史引用（操作日志关联到操作用户 id）的表，id 复用会导致「老数据指向新用户」这种诡异 bug。
`AUTOINCREMENT` 保证 id 单调递增、永不复用。

> ⚠️ 代价：`AUTOINCREMENT` 会多一次 `sqlite_sequence` 表的读写，插入略慢一点点。
> 对本项目的数据量来说完全无所谓。

### 3.3 SQLite 存日期时间的常见做法与坑

**做法**：存**文本** `YYYY-MM-DD HH:MM:SS`。

**本项目就是这么做的**（`backend/src/db/migrate.rs:511`）：

```rust
pub fn now_string() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}
```

**为什么不用 SQLite 的 `DATE` / `DATETIME` 类型？**
因为 SQLite **没有真正的日期类型**——`DATE` 只是 TEXT 的别名（NUMERIC 亲和性）。
存进去的还是字符串，那还不如**明明白白写成 TEXT**，三种引擎行为完全一致。

**这种做法的好处**：`YYYY-MM-DD HH:MM:SS` 的**字典序 == 时间序**，
所以 `ORDER BY created_at DESC` 直接可用，**不需要任何转换函数**。

**坑 1：格式必须统一**。
`2026-01-01 00:00:00` 和 `2026-1-1 0:00:00` 字典序不同，
混用会导致排序错乱。本项目所有时间都由 `now_string()` 生成，格式绝对统一。

**坑 2：带时区的写法会错乱**。
`2026-01-01T00:00:00+08:00` 和 `2026-01-01 00:00:00` 混存时字典序不再等于时间序。
本项目**不存时区**，统一用服务器本地时间（`chrono::Local`）。

**坑 3：SQLite 的日期函数只认部分格式**。
`date('2026-01-01 00:00:00')` 能用，`date('2026/01/01')` 不行。
跨引擎查询时更要注意——MySQL 的 `DATE()` 和 Postgres 的 `to_date()` 参数格式要求都不同。

### 3.4 PRAGMA 常用项

**是什么**：`PRAGMA` 是 SQLite 的「配置开关」命令，不属于标准 SQL。

```sql
PRAGMA journal_mode;        -- 查看当前日志模式
PRAGMA journal_mode = WAL;  -- 切换到 WAL
PRAGMA busy_timeout = 5000; -- 锁等待 5 秒
PRAGMA foreign_keys;        -- 查看外键强制是否开启
PRAGMA table_info(sys_user);-- 查看表结构
```

| PRAGMA | 作用 | 本项目的取值 |
| --- | --- | --- |
| `journal_mode` | 日志模式：`DELETE` / `WAL` / `TRUNCATE` / `MEMORY` / `OFF` | **未显式设置**（见第 3.5 节） |
| `busy_timeout` | 遇到锁时等待多少毫秒再报 `database is locked` | **5000ms**（SQLx 驱动默认值，见下） |
| `foreign_keys` | 是否强制执行外键约束 | **ON**（SQLx 驱动默认值） |
| `table_info(表名)` | 查看列名、类型、是否非空、默认值、是否主键 | 排查表结构用 |

> **关于 `busy_timeout = 5000` 和 `foreign_keys = ON` 的来源**：
> 这两项是 **SQLx 的 SQLite 驱动默认值**，不是本项目代码里写的。
> SQLx 的 `SqliteConnectOptions::default()` 里明确写着：
> `busy_timeout: Duration::from_secs(5)`，且「我们默认开启外键强制（SQLite 为了向后兼容默认是关的）」。
> 本项目的建连方式是 `AnyPoolOptions::connect(&url)`（`backend/src/db/pool.rs:244`），
> 走的是**连接 URL 解析**这条默认路径，所以拿到了驱动默认值。
> 根目录 `README.md` 的「已知限制」里也写了：「高并发写入依赖 5s busy_timeout」。

**怎么在项目里执行 PRAGMA？**
最直接的办法是把它当普通 SQL 执行：

```rust
sqlx::query("PRAGMA journal_mode = WAL").execute(&ds.pool).await?;
```

> ⚠️ 但注意：PRAGMA 大多作用于「**当前连接**」。
> 连接池有 10 条连接（`max_connections = 10`），
> 你在连接 A 上设的 PRAGMA，对连接 B 不生效。
> 这也是本项目**不开 WAL** 的原因之一（见下节）。

### 3.5 为什么本项目没开 WAL？

**是什么**：WAL（Write-Ahead Logging，预写日志）是一种日志模式，
把「写日志」和「写数据」拆成两个文件，**读与写可以并发**，是 SQLite 提升并发能力最有效的手段。

**本项目没开 WAL 的原因**（根目录 `README.md` 已记录这个已知限制）：

> SQLite 未启用 WAL（SQLx `Any` 驱动无法通过 URL 设 PRAGMA），高并发写入依赖 5s busy_timeout

**展开说清楚「为什么 URL 设不了」**：
本项目的连接串由 `backend/src/db/pool.rs:210` 的 `sqlite_url()` 生成：

```rust
format!("sqlite:{normalized}?mode=rwc")
```

而 SQLx 的 SQLite **连接 URL 解析器只认 4 个查询参数**：`mode`、`cache`、`immutable`、`vfs`。
传任何别的参数会直接报错 `unknown query parameter`。
所以 `sqlite:xxx.db?mode=rwc&journal_mode=WAL` **是行不通的**。

要设 PRAGMA，得用 `SqliteConnectOptions` 链式 API：

```rust
SqliteConnectOptions::new()
    .filename("data/primary.db")
    .create_if_missing(true)
    .journal_mode(SqliteJournalMode::Wal)
    .busy_timeout(Duration::from_secs(5))
```

**但本项目用的是 `AnyPool`**——一个「统一三种引擎」的池子。
`AnyPool` 只接受**连接字符串**，拿不到 `SqliteConnectOptions` 这种「具体引擎的选项对象」。
换句话说：**用 `Any` 驱动 = 放弃了对 SQLite 做精细 PRAGMA 配置的能力**。

> 这是一个真实的「架构取舍」：本项目要「一套 SQL 跑三种引擎」，代价就是 SQLite 的调优空间变小。
> 如果将来要上生产、并发写入压力大，正确的做法是给 SQLite 数据源**单独开一条通道**，
> 用具体的 `SqlitePool` 而不是 `AnyPool`，然后就可以设 WAL 了。

### 3.6 SQLite 类型宽松带来的坑

**坑 1：字符串参与算术**

```sql
SELECT 'abc' + 1;   -- SQLite 返回 1（'abc' 被当成 0）
-- MySQL  返回 NULL（严格模式报错）
-- Postgres 直接报错：invalid input syntax for type integer
```

**坑 2：数字与字符串比较**

```sql
SELECT 10 = '10';   -- SQLite 返回 0（不同类型不相等）
```

**坑 3：TEXT 列的排序是字典序**

```sql
-- 假设某 TEXT 列存了 '10' 和 '9'
SELECT col FROM t ORDER BY col;  -- 结果是 '10' 在前（因为 '1' < '9'）
```

**坑 4：`INTEGER` 列塞进非数字**

```sql
CREATE TABLE t (id INTEGER);
INSERT INTO t VALUES ('abc');   -- SQLite 存成文本 'abc'，不报错
SELECT id + 1 FROM t;           -- 结果是 1（'abc' → 0）
```

**在本项目里这些坑怎么被规避的？**
靠**三条铁律**：

1. **Rust 侧类型严格**：所有 id、计数都用 `i64`，用 `.bind(id)` 绑整数；
2. **所有 SQL 走参数绑定**，值不会被字符串拼接搞出类型歧义；
3. **布尔只用 0/1**，不用 `'true'`/`'false'` 字符串。

> ⚠️ 迁移到 Postgres 时这些坑会**变成硬报错**（强类型数据库）。
> 这也是为什么 MySQL / Postgres 的迁移脚本要把所有整数列写成 `BIGINT` 而不是 `INT`：
> `INT` 是 4 字节，Rust 侧 `try_get::<i64>()` 读会类型不匹配。

### 3.7 SQLite 的单写者限制与 `busy_timeout`

**是什么**：SQLite 的数据库文件在任意时刻**只能有一个写事务**。
即使是 WAL 模式，同一时刻也只能有**一个写者**（但读者可以并发）。

**所以 SQLite 的并发瓶颈在「写」上**：
读多写少的场景（如本项目的管理后台）没问题；
高频写入（比如本项目的操作日志中间件，每个请求都写一行）会产生锁竞争。

**`busy_timeout` 是干什么的？**
当一个连接想写、但锁被别人占着时，
它会**等待** `busy_timeout` 毫秒再报错 `database is locked`。
SQLx 默认 5000ms（5 秒）。

**本项目的实际情况**：
- `primary` 的 `max_connections = 10`，`analytics` 的 `max_connections = 5`；
- 操作日志写在 `analytics`，与业务写入**分库**，锁竞争被隔离；
- 单机开发/演示场景，5 秒等待绰绰有余。

> ⚠️ 踩坑：`busy_timeout` **只对「等锁」有效**。
> 如果两个连接**同时**开启**写事务**（`BEGIN IMMEDIATE`），后来者会直接拿到 `SQLITE_BUSY`，
> 而不是等待——这叫「升级锁（lock upgrade）失败」。
> 本项目的迁移器用的是普通 `BEGIN`（延迟事务），先读后写，所以避开了这个问题。

### 3.8 用命令行或 GUI 看数据

**方式 1：`sqlite3` 命令行**（需要先装 SQLite CLI）。

```powershell
# 打开数据库
sqlite3 backend/data/primary.db

# 常用命令
.tables                 -- 列出所有表
.schema sys_user        -- 查看建表语句
PRAGMA table_info(sys_user);   -- 查看列信息
.headers on
.mode column
SELECT id, username, status FROM sys_user LIMIT 10;

# 查迁移历史（后端 README 第 4.5 节给的命令）
SELECT installed_rank, version, description, checksum, success FROM flyway_schema_history;
```

> 后端 README 里已经给了这条查迁移历史的命令，排查「为什么没建表」时第一个就该跑它。

**方式 2：DB Browser for SQLite**（免费 GUI，推荐初学者）
下载后打开 `backend/data/primary.db`，可以像 Excel 一样看数据、看表结构、跑 SQL。

**方式 3：VS Code 插件**
安装 `SQLite Viewer` 之类的扩展，右键 `.db` 文件即可打开。

**方式 4：项目自带的 Rust 代码**
`backend/tests/api_test.rs` 就是用「临时目录 + 真实迁移 + 真实 SQL」做验证的，
读它能学到「怎么在代码里查库」。

---

## 4. SQLx 查询写法（本项目 Rust 侧）

> **边界说明**：本章只讲 **SQL 怎么写、怎么安全地写**。
> Rust 语法本身（`async`/`await`/所有权/泛型）请看 `docs/12`。

### 4.1 运行时查询 API

**是什么**：SQLx 提供两套查询方式，本项目**只用运行时那一套**。

| | 编译期宏 | 运行时查询（本项目用这个） |
| --- | --- | --- |
| 写法 | `sqlx::query!("SELECT ...")` | `sqlx::query("SELECT ...")` |
| 需要编译期连库吗 | ✅ 需要（`DATABASE_URL` 必须可连） | ❌ 不需要 |
| 返回类型 | 编译期生成好的结构体 | `Row`，运行时手动映射 |
| 改了表结构 | **编译不过**（优点） | 编译不报错（要靠测试发现） |

**本项目为什么禁用编译期宏**（`CONTRACT.md` 第 10 节）：
CI 与本地构建环境不保证有数据库，编译期连库会让 `cargo build` 直接失败。
所以统一用运行时查询 + 手动映射。

**四个取数方法**：

| 方法 | 返回 | 什么时候用 |
| --- | --- | --- |
| `.fetch_one(&pool)` | `Row`（**必须有且仅有一行**） | `SELECT COUNT(*)`、按唯一键查 |
| `.fetch_optional(&pool)` | `Option<Row>` | 按 id 查，**可能查不到** |
| `.fetch_all(&pool)` | `Vec<Row>` | 列表查询 |
| `.execute(&pool)` | `QueryResult` | INSERT / UPDATE / DELETE |

**本项目真实用法**：

```rust
// fetch_one：统计数量（backend/src/repository/user.rs:103）
let row = sqlx::query(&sql)
    .bind(keyword)
    .bind(pattern.clone())
    .bind(pattern)
    .bind(status)
    .bind(status)
    .bind(dept_id)
    .bind(dept_id)
    .fetch_one(&ds.pool)
    .await?;
Ok(row.try_get::<i64, _>(0)?)

// fetch_optional：按 id 查（backend/src/repository/user.rs:153）
let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
match row {
    Some(row) => Ok(Some(UserRow::from_row(&row)?)),
    None => Ok(None),
}

// fetch_all：列表（backend/src/repository/user.rs:130）
let rows = sqlx::query(&sql)
    .bind(...)  // 依次绑定
    .fetch_all(&ds.pool)
    .await?;
let mut result = Vec::with_capacity(rows.len());
for row in rows {
    result.push(UserRow::from_row(&row)?);
}
Ok(result)

// execute：写操作（backend/src/repository/user.rs:272）
let result = sqlx::query(&sql).bind(id).execute(&ds.pool).await?;
Ok(result.rows_affected() > 0)
```

### 4.2 手动行映射（`row.try_get`）

**是什么**：本项目**不用** `#[derive(sqlx::FromRow)]`，
而是用 `row.try_get::<T, _>("列名")` 逐列取值。

**三种写法**：

```rust
// ① 不写类型 —— 由字段类型推断
let id: i64 = row.try_get("id")?;
let username: String = row.try_get("username")?;

// ② 显式写类型 + 列名（可空列必须这么写）
let nickname: Option<String> = row.try_get::<Option<String>, _>("nickname")?;
let dept_id: Option<i64> = row.try_get::<Option<i64>, _>("dept_id")?;

// ③ 按列序号读（只适合单列的统计查询）
let count: i64 = row.try_get::<i64, _>(0)?;
```

**为什么可空列必须显式写 `Option<T>`？**
因为 `try_get` 是**按目标类型去解码**的。
数据库里这一列是 `NULL`，而你让它解成 `String`，就会类型不匹配而报错。
写成 `Option<String>`，SQLx 就能把 `NULL` 正确解成 `None`。

**本项目的两种「可空列处理风格」**（都合理，看个人偏好）：

```rust
// 风格 A：映射层兜底成空串（backend/src/repository/user.rs:60）
nickname: row.try_get::<Option<String>, _>("nickname")?.unwrap_or_default(),
email:    row.try_get::<Option<String>, _>("email")?.unwrap_or_default(),

// 风格 B：保留 Option，交给上层决定（backend/src/repository/user.rs:72）
dept_id:   row.try_get::<Option<i64>, _>("dept_id")?,
dept_name: row.try_get::<Option<String>, _>("dept_name")?,
```

**为什么风格 A 要在映射层统一兜底？**
因为业务代码里大多数地方想要「空字符串」而不是 `None`。
在映射层统一处理后，上层服务代码就不用到处写 `unwrap_or_default()`。

> ⚠️ 踩坑：**列名写错不会编译报错**，只会在运行时报 `column not found`。
> 而且 `try_get` 传的必须是**SQL 里的列名或别名**——
> 本项目用别名的地方要特别注意：
> `d.dept_name AS dept_name` 之后要 `try_get("dept_name")`；
> `COUNT(*) AS cnt` 之后要 `try_get("cnt")`（`backend/src/repository/screen.rs:48`）。

### 4.3 动态查询条件的两种安全做法

**场景**：用户勾选了哪些筛选条件是**运行时才知道的**。

**做法 A：哨兵值（条件式 `.bind()`）——本项目实际使用**

见第 2.2 节。SQL 固定，条件用「参数和哨兵比较」来开关。

```rust
// backend/src/repository/user.rs:92
let sql = ds.sql(
    "SELECT COUNT(*) FROM sys_user u LEFT JOIN sys_dept d ON d.id = u.dept_id \
     WHERE (? = '' OR u.username LIKE ? OR u.nickname LIKE ?) \
       AND (? = -1 OR u.status = ?) \
       AND (? = 0 OR u.dept_id = ?)",
);
```

**优点**：SQL 语句**始终只有一种形状**，数据库可以缓存执行计划；代码里没有一行字符串拼接。

**做法 B：`QueryBuilder` —— sqlx 0.8 提供，**本项目未使用**

`QueryBuilder` 让你「安全地」拼 SQL：它自己管参数编号，值一律走参数通道。

```rust
use sqlx::{QueryBuilder, Postgres, Sqlite};

let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("SELECT id, username FROM sys_user WHERE 1=1");
if let Some(status) = query.status {
    qb.push(" AND status = ").push_bind(status);
}
if let Some(keyword) = &query.keyword {
    qb.push(" AND (username LIKE ").push_bind(format!("%{keyword}%"))
        .push(" OR nickname LIKE ").push_bind(format!("%{keyword}%"))
        .push(")");
}
qb.push(" ORDER BY id ASC LIMIT ").push_bind(query.limit())
  .push(" OFFSET ").push_bind(query.offset());

let rows = qb.build().fetch_all(&ds.pool).await?;
```

**优点**：条件数量可变时最自然。
**注意**：`QueryBuilder` 是**按具体数据库类型**泛型的（`QueryBuilder<Sqlite>` / `<Postgres>` / `<MySql>`），
而本项目用的是 **`Any` 驱动**——`Any` 没有对应的 `QueryBuilder` 变体，
所以在本项目里用不了 `QueryBuilder`。这正是本项目选择「哨兵值」方案的原因之一。

> ⚠️ 绝对不要做的事：
> ```rust
> // ❌❌❌ 字符串拼接用户输入 = SQL 注入
> let sql = format!("SELECT ... WHERE username = '{}'", keyword);
> ```
> 即使你觉得「keyword 已经过滤过了」，只要**过滤逻辑有漏洞**就会被绕过。
> 白名单 / 参数绑定是唯一可靠的做法。

### 4.4 分页查询写法

**SQL 部分**（`backend/src/repository/user.rs:123`）：

```sql
ORDER BY u.id ASC LIMIT ? OFFSET ?
```

**Rust 部分**（`backend/src/models/common.rs:37`）：

```rust
macro_rules! impl_paged {
    ($ty:ty) => {
        impl $ty {
            pub fn offset(&self) -> i64 {
                (self.page.max(1) - 1) * self.page_size.max(1)
            }
            pub fn limit(&self) -> i64 {
                self.page_size.clamp(1, 200)
            }
        }
    };
}
```

**注意 `limit()` 里的 `clamp(1, 200)`**——
这是**防止前端传 `pageSize=1000000` 把整表读进内存**的保险丝。
`offset()` 里的 `page.max(1)` 防止 `page=0` 或负数算出负的 OFFSET。

> ⚠️ `OFFSET` 传负数在 SQLite 里会被当成 0，在 Postgres 里**直接报错**。
> `.max(1)` 就是防这个。

### 4.5 事务

**是什么**：一段「要么全部成功、要么全部回滚」的数据库操作。

**三个 API**：

```rust
let mut tx = ds.pool.begin().await?;      // 开事务
// ... 用 &mut *tx 执行若干条 SQL ...
tx.commit().await?;                        // 提交
// 或者
tx.rollback().await?;                      // 回滚
```

**本项目真实用法 1：插入后取自增 id**（`backend/src/repository/user.rs:201`）：

```rust
let mut tx = ds.pool.begin().await?;
sqlx::query(&sql).bind(...).execute(&mut *tx).await?;
let id = last_inserted_id(ds.kind, &mut tx).await?;
tx.commit().await?;
Ok(id)
```

**本项目真实用法 2：覆盖式授权**（`backend/src/repository/role.rs:224`）：

```rust
let mut tx = ds.pool.begin().await?;
sqlx::query(&delete_sql).bind(role_id).execute(&mut *tx).await?;
for menu_id in menu_ids {
    sqlx::query(&insert_sql).bind(role_id).bind(*menu_id).execute(&mut *tx).await?;
}
tx.commit().await?;
```

> **为什么要用事务？**
> - 插入 + 取自增 id：**必须同事务**，否则 `last_insert_rowid()` 可能取到别的连接的 id；
> - 先删后插：**必须同事务**，否则中途失败会留下「一个菜单都没授权」的残缺状态；
> - 迁移脚本：**必须每脚本一个独立事务**，这是 Flyway 的核心纪律（见第 5.6 节）。

> **事务里的连接是固定的**：整个事务都在**同一条连接**上执行，
> 所以 `&mut *tx` 传参是必须的（`Executor` 的实现要求独占借用）。

### 4.6 `?` 占位符 vs `$1`，与 `rewrite_placeholders`

**是什么**：三种引擎的参数占位符语法不一样：

| 引擎 | 占位符 | 例子 |
| --- | --- | --- |
| SQLite | `?` | `SELECT * FROM t WHERE id = ?` |
| MySQL | `?` | `SELECT * FROM t WHERE id = ?` |
| PostgreSQL | `$1`, `$2`, ... | `SELECT * FROM t WHERE id = $1` |

**本项目怎么解决？**
业务 SQL **一律写 `?`**，需要写 Postgres 时由后端改写。

**入口**（`backend/src/db/pool.rs:98`）：

```rust
pub fn sql(&self, sql: &str) -> String {
    match self.kind {
        DbKind::Postgres => rewrite_placeholders(sql),
        _ => sql.to_string(),
    }
}
```

**用法**（每个 repository 函数的第一行）：

```rust
let sql = ds.sql("SELECT id, username FROM sys_user WHERE id = ?");
let row = sqlx::query(&sql).bind(id).fetch_optional(&ds.pool).await?;
```

**改写函数**（`backend/src/db/pool.rs:297`）扫一遍字符串，把**字符串字面量之外**的 `?` 换成 `$1`、`$2`……

**怎么避免把字符串字面量里的问号也替换掉？**
`rewrite_placeholders` 用一个**状态机**跟踪当前处在哪种上下文里：

| 状态 | 含义 |
| --- | --- |
| `in_single` | 在 `'...'` 单引号字符串里 |
| `in_double` | 在 `"..."` 双引号标识符里 |
| `in_backtick` | 在 `` `...` `` 反引号标识符里 |
| `in_line_comment` | 在 `-- ...` 行注释里 |
| `in_block_comment` | 在 `/* ... */` 块注释里 |
| `$$...$$` | Postgres 的美元引用字符串（特殊处理，整体原样拷贝） |

只有**不在任何这些上下文里**的 `?`，才被当成占位符。

**这个行为有单元测试守着**（`backend/src/db/pool.rs:458`）：

```rust
#[test]
fn 占位符改写只替换真正的参数位() {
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
```

> ⚠️ 为什么这个细节这么重要？
> 因为**改写后的参数编号必须和 `.bind()` 的顺序严格对应**。
> 如果字符串里的 `?` 被误当成占位符，编号就会错位，
> 结果是「查出来的数据全错」或者「参数个数对不上直接报错」——
> 而且这种 bug 只在 Postgres 数据源上出现，SQLite 下永远测不出来。

### 4.7 Any 驱动下 `COUNT(*)` 等返回类型的注意事项

**是什么**：本项目用 `sqlx::any::AnyPool`——一个「不关心底层是哪种数据库」的统一池。
好处是一套代码跑三种引擎；代价是**类型信息在编译期拿不到**，返回类型要靠约定统一。

**本项目的统一约定**（`backend/README.md` 第 4.4 节）：

| 场景 | 统一做法 |
| --- | --- |
| 占位符 | 一律 `?`，Postgres 由后端改写成 `$1,$2,...` |
| 布尔 | 一律 INTEGER `0/1` 存库 |
| 时间 | 一律 TEXT `YYYY-MM-DD HH:MM:SS` |
| 整数 | MySQL/Postgres 脚本统一用 `BIGINT`，保证 `try_get::<i64>()` 通用 |

**`COUNT(*)` 的读取**（本项目全项目统一的写法）：

```rust
let row = sqlx::query(&sql).fetch_one(&ds.pool).await?;
Ok(row.try_get::<i64, _>(0)?)
```

三引擎的 `COUNT(*)` 返回类型：

| 引擎 | `COUNT(*)` 返回 | 能 `try_get::<i64>` 吗 |
| --- | --- | --- |
| SQLite | INTEGER | ✅ |
| MySQL | BIGINT（无符号） | ✅（值在 i64 范围内时） |
| PostgreSQL | bigint | ✅ |

**读取聚合结果的三条经验**：

1. **`COUNT(*)` 用 `try_get::<i64, _>(0)`** —— 按**序号**读，因为没有列名。
2. **`SUM` / `AVG` 不要直接读** —— 类型跨引擎不一致（本项目刻意不用，见第 2.4 节）。
   真要用，先 `CAST(... AS INTEGER)` 或在 Rust 里自己算。
3. **可空聚合结果用 `Option<T>`** —— 例如 `MAX(created_at)` 在没有数据时是 NULL，
   本项目就是这样读的（`backend/src/repository/screen.rs:95`）：
   ```rust
   let last_time: Option<String> = row.try_get("last_time")?;
   ```

> ⚠️ 踩坑：`try_get` 的类型不匹配时，报错信息通常很模糊
> （类似 `mismatched types; Rust type i64, SQL type TEXT`）。
> 排查顺序：① 列名对不对（含别名）；② 是不是 NULL；③ 是不是跨引擎类型差异。

---

## 5. 数据库版本管理（自研 Flyway 风格迁移器）

> **本章是本项目最有特色的部分**。
> 迁移器代码在 `backend/src/db/migrate.rs`（约 620 行），是**纯逻辑 + 可单测**的。

### 5.1 目录约定

**是什么**：迁移脚本按「引擎 / 数据源 / 版本号」三级存放。

```text
backend/migrations/
├── sqlite/
│   ├── primary/                       ← primary 数据源（SQLite）
│   │   ├── V1__init_schema.sql        ← 建表
│   │   ├── V2__init_data.sql          ← 种子数据
│   │   └── V3__add_screen_menu.sql    ← 新增「监控大屏」菜单
│   └── analytics/                     ← analytics 数据源（SQLite）
│       └── V1__init_operation_log.sql ← 操作日志表
├── mysql/
│   └── primary/
│       └── V1__init_schema.sql
└── postgres/
    └── primary/
        └── V1__init_schema.sql
```

**规则**：`backend/migrations/<引擎>/<数据源名>/V*.sql`

- `<引擎>` 必须是 `sqlite` / `mysql` / `postgres`（对应 `DbKind::as_str()`）；
- `<数据源名>` 必须与 `datasources.toml` 里的段名**一致**（`primary` / `analytics`）；
- 目录由 `migrations_root()`（`backend/src/config.rs:95`）= `backend/migrations` 定位，
  再拼上配置里的 `migrations` 字段（`backend/src/db/pool.rs:267`）。

> **为什么按引擎分目录？**
> 因为**同一套表结构在三种引擎里的 DDL 不一样**：
> SQLite 用 `INTEGER PRIMARY KEY AUTOINCREMENT`，MySQL 用 `BIGINT AUTO_INCREMENT`，
> Postgres 用 `BIGSERIAL PRIMARY KEY`。
> 分目录才能让每个引擎用自己的脚本。

> **注意**：本项目**只有 primary 有 mysql / postgres 脚本**，
> analytics 目前只有 sqlite 版本。想在 MySQL 上跑 analytics，
> 需要自己补 `backend/migrations/mysql/analytics/V1__init_operation_log.sql`。

### 5.2 版本号规则与文件名解析

**是什么**：文件名就是版本号的唯一载体。

**格式**：`V{整数版本号}__{描述}.sql`

**解析代码**（`backend/src/db/migrate.rs:84`）：

```rust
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
    // ...
}
```

**规则拆解**：

| 规则 | 不满足会怎样 | 为什么严格 |
| --- | --- | --- |
| 必须以 `V` 开头 | 报错「必须以 V 开头」 | 文件名就是版本载体 |
| 必须有**两个**下划线 `__` | 报错「版本号与描述之间需要两个下划线」 | `__` 是版本号与描述的分隔符 |
| 版本号必须全是**数字** | 报错「版本号必须是数字」 | 版本号要能被解析成整数并排序 |
| 以 `.sql` 结尾 | 非 `.sql` 文件直接跳过（`scan_scripts` 第 255 行） | 目录里可以放说明文件 |
| 版本号**不能重复** | 启动失败（见下） | 重复意味着「该执行哪个」无法确定 |

**单元测试**（`backend/src/db/migrate.rs:523`）：

```rust
assert_eq!(parse_script_name("V1__init_schema.sql").unwrap(), (1, "init_schema".to_string()));
assert_eq!(parse_script_name("V12__add_index.sql").unwrap(), (12, "add_index".to_string()));
assert!(parse_script_name("V1_init.sql").is_err());   // 只有一个下划线
assert!(parse_script_name("1__init.sql").is_err());    // 没有 V
assert!(parse_script_name("Vx__init.sql").is_err());   // 版本号不是数字
```

**重复版本号会怎样？**（`backend/src/db/migrate.rs:260`）：

```rust
if let Some(existing) = seen.get(&version) {
    return Err(AppError::BadRequest(format!(
        "迁移脚本版本号重复：V{version} 同时对应 {existing} 与 {file_name}"
    )));
}
```

**→ 启动直接失败**，并明确告诉你哪两个文件撞了。

### 5.3 排序规则：字符串排序 vs 数字排序

**是什么**：迁移脚本**必须按版本号升序**执行。这是 Flyway 的核心规则。

**本项目的实现**（`backend/src/db/migrate.rs:279`）：

```rust
// 按版本号升序 —— Flyway 的核心规则：新版本永远在后面执行。
scripts.sort_by_key(|s| s.version);
```

**关键点：先解析成 `i64` 再排序。**

如果直接按**文件名字符串**排序，会出现这个经典 bug：

```text
V1__init.sql
V10__add_menu.sql
V2__init_data.sql     ← 字符串排序时 '1' < '2'，所以 V10 排在 V2 前面！
V9__fix.sql
```

字符串排序的结果是 `V1, V10, V2, V9`——**完全错误的执行顺序**。

**正确做法（本项目采用的）**：

```rust
let version = version_part.parse::<i64>()?;   // 先转成数字
scripts.sort_by_key(|s| s.version);            // 再按数字排序
```

排序结果是 `V1, V2, V9, V10`——正确。

> ⚠️ 踩坑：如果哪天有人改成按文件名排序（`sort_by(|a,b| a.file_name.cmp(&b.file_name))`），
> 这个 bug **本地看不出问题**（只有 3 个脚本时顺序恰好对），
> 等你有了 V10 才暴露。所以这段代码的注释里特意写了「Flyway 的核心规则」。

### 5.4 checksum 校验（Flyway validate）

**是什么**：每个脚本的内容算一个 **SHA-256** 指纹存进历史表。
下次启动时重新算一遍，对不上就**拒绝启动**。

**计算函数**（`backend/src/db/migrate.rs:130`）：

```rust
pub fn compute_checksum(content: &str) -> String {
    let normalized = normalize_content(content);
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    format!("{:x}", hasher.finalize())
}
```

**为什么要先 `normalize_content`？**（`backend/src/db/migrate.rs:121`）：

```rust
pub fn normalize_content(content: &str) -> String {
    let without_bom = content.strip_prefix('\u{feff}').unwrap_or(content);
    without_bom.replace("\r\n", "\n").replace('\r', "\n")
}
```

因为**同一份脚本在 Windows 上可能被存成 CRLF、在 Linux 上存成 LF**，
如果直接对原始字节算 SHA-256，两边算出来的值就不同——
Windows 上开发好好的，CI 的 Linux 上会误判成「脚本被篡改」而拒绝启动。
所以先把 BOM 去掉、换行统一成 `\n` 再算。

**校验点**（`backend/src/db/migrate.rs:313`）：

```rust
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
```

**另一个方向的校验**（`backend/src/db/migrate.rs:300`）：

```rust
for migration in applied {
    if !scripts.iter().any(|s| s.version == migration.version) {
        return Err(AppError::BadRequest(format!(
            "迁移校验失败：版本 V{}（{}）已执行过，但本地找不到对应脚本，请恢复该文件或人工修复数据库",
            migration.version, migration.script
        )));
    }
}
```

**为什么校验和不一致必须启动失败？**
用本项目自己的话（`backend/src/db/migrate.rs:290`）：

> 如果允许继续，环境 A 用新脚本、环境 B 用老脚本，同样的「版本号」在两个环境里其实是两套结构，排查问题会非常痛苦。

换句话说：**「V3 在 A 机器上是加字段，在 B 机器上是删表」——版本号骗人，数据库结构分叉。**
宁可启动失败，也不让这种状态悄悄存在。

> ⚠️ 踩坑：**不是所有「改了脚本」都会被抓到。**
> 校验和只覆盖**磁盘上的脚本文件**。
> 如果有人直接用 `sqlite3` 命令行改了数据库结构（没写迁移脚本），
> 迁移器**发现不了**——历史表里的 checksum 和磁盘脚本还是一致的。
> 所以规矩是：**表结构只能通过迁移脚本改**。

### 5.5 `flyway_schema_history` 历史表

**是什么**：每个数据源里都有一张，记录「哪些脚本执行过、什么时候、耗时多少」。

**建表语句**（`backend/src/db/migrate.rs:337`，按引擎分支）：

```sql
-- SQLite
CREATE TABLE IF NOT EXISTS flyway_schema_history (
    installed_rank INTEGER PRIMARY KEY AUTOINCREMENT,
    version INTEGER NOT NULL,
    description TEXT,
    script TEXT,
    checksum TEXT,
    installed_by TEXT,
    installed_on TEXT,
    execution_time_ms INTEGER,
    success INTEGER NOT NULL DEFAULT 1
);

-- MySQL：installed_rank 改成 BIGINT NOT NULL AUTO_INCREMENT + PRIMARY KEY (installed_rank)
-- Postgres：installed_rank 改成 BIGSERIAL PRIMARY KEY
```

| 字段 | 含义 |
| --- | --- |
| `installed_rank` | 执行顺序号（自增）。**「顺序」和「版本号」是两个概念**：`V2` 可能比 `V1` 先装（不可能），但版本号和 rank 通常一致 |
| `version` | 脚本版本号（整数） |
| `description` | 描述（文件名 `__` 后面的部分） |
| `script` | 完整文件名，如 `V1__init_schema.sql` |
| `checksum` | 执行时的 SHA-256（64 位十六进制） |
| `installed_by` | 执行者标识（`USERNAME` / `USER` 环境变量，取不到时是 `management-backend`，见 `backend/src/db/migrate.rs:383`） |
| `installed_on` | 执行时间，TEXT `YYYY-MM-DD HH:MM:SS` |
| `execution_time_ms` | 执行耗时（毫秒） |
| `success` | 1=成功 |

**写历史记录的代码**（`backend/src/db/migrate.rs:480`）：

```rust
let insert_sql = ds.sql(
    "INSERT INTO flyway_schema_history (version, description, script, checksum, installed_by, installed_on, execution_time_ms, success) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
);
```

> ⚠️ 注意：`success` 字段虽然存在，但本项目**只在成功时写历史**——
> 失败的脚本会先回滚事务，**不会留下历史记录**。
> 所以本项目的历史表里 `success` 永远是 1。这和官方 Flyway「失败也记一条 success=0」的做法略有不同，
> 但对本项目来说更简单：失败即回滚，下次启动会**重新尝试**这个脚本。

**怎么查**（后端 README 第 4.5 节给的命令）：

```powershell
sqlite3 backend/data/primary.db "SELECT installed_rank, version, description, checksum, success FROM flyway_schema_history;"
```

### 5.6 每个脚本一个独立事务

**是什么**：每个迁移脚本在**自己的事务**里执行。

**代码**（`backend/src/db/migrate.rs:462`）：

```rust
async fn apply_script(ds: &DataSource, script: &MigrationScript) -> Result<(), AppError> {
    let started = Instant::now();
    let mut tx = ds.pool.begin().await.map_err(|e| { ... })?;

    for statement in split_statements(&script.sql) {
        if let Err(e) = sqlx::query(&statement).execute(&mut *tx).await {
            // 出错时主动回滚
            let _ = tx.rollback().await;
            return Err(AppError::Internal(format!(
                "迁移脚本 {} 执行失败：{e}\nSQL: {}",
                script.file_name, statement
            )));
        }
    }

    // ... 写历史记录 ...

    tx.commit().await.map_err(|e| { ... })?;
    Ok(())
}
```

**为什么必须每个脚本一个事务？**
用本项目注释里的话（`backend/src/db/migrate.rs:460`）：

> 脚本中途失败时，数据库会回滚到执行这个脚本之前的状态，不会出现「建了一半表」的中间态；历史记录也不会被写进去。

举个例子：`V1__init_schema.sql` 里有 9 张表的建表语句。
如果第 8 张表因为语法错误失败了——
- **有事务**：前 7 张表全部回滚，数据库还是干净的，下次启动重试整个 V1；
- **无事务**：前 7 张表留在库里，数据库处于「半截状态」，
  而且历史表里**没有** V1 的记录 → 下次启动会**再执行一遍 V1** → 前 7 张表因为 `IF NOT EXISTS` 而跳过，
  第 8 张还是失败——问题被掩盖了，很难排查。

**SQL 语句是怎么切分的？**（`backend/src/db/migrate.rs:142` 的 `split_statements`）

SQLx 一次 `execute` 只接受**一条**语句，所以脚本必须先切开。
切分逻辑要跳过四种上下文：

| 上下文 | 例子 |
| --- | --- |
| 单引号字符串 | `'a;b'` 里的分号不是语句分隔符 |
| 双引号标识符 | `"a;b"` |
| 反引号标识符 | `` `a;b` `` |
| 行注释 | `-- 注释 ; 里的分号` |
| 块注释 | `/* 注释 ; */` |

**单元测试**（`backend/src/db/migrate.rs:553`）：

```rust
let sql = "-- 建表\nCREATE TABLE a (id INTEGER);\nCREATE TABLE b (name TEXT DEFAULT 'a;b');\n/* 注释 ; */\nINSERT INTO a VALUES (1);";
let statements = split_statements(sql);
assert_eq!(statements.len(), 3);
assert!(statements[1].contains("'a;b'"));
```

### 5.7 幂等性：`applied` 与 `skipped`

**是什么**：同一个脚本**不会被执行两次**。

**机制**：

1. 启动时先读历史表（`load_applied`，`backend/src/db/migrate.rs:390`）；
2. 扫描磁盘脚本（`scan_scripts`）；
3. 用 `plan_migrations` 比对，算出每个脚本是 `Skip` 还是 `Apply`
   （`backend/src/db/migrate.rs:292`）；
4. 按计划执行。

**日志输出**（`backend/src/lib.rs:57`）：

```rust
let report = db::migrate::run_migrations(ds).await?;
tracing::info!(
    datasource = %name,
    applied = report.applied.len(),
    skipped = report.skipped.len(),
    "迁移完成"
);
```

**你会看到的真实日志**：

```text
INFO 迁移执行完成 datasource=primary script=V1__init_schema.sql version=1
INFO 迁移执行完成 datasource=primary script=V2__init_data.sql version=2
INFO 迁移执行完成 datasource=primary script=V3__add_screen_menu.sql version=3
INFO 迁移完成 datasource=primary applied=3 skipped=0
```

第二次启动：

```text
INFO 迁移已执行过，跳过 datasource=primary script=V1__init_schema.sql
INFO 迁移已执行过，跳过 datasource=primary script=V2__init_data.sql
INFO 迁移已执行过，跳过 datasource=primary script=V3__add_screen_menu.sql
INFO 迁移完成 datasource=primary applied=0 skipped=3
```

**新增一个 V4 之后**：

```text
INFO 迁移完成 datasource=primary applied=1 skipped=3
```

**集成测试守着这个行为**（`backend/tests/api_test.rs:549`）：

```rust
// V1 建表 + V2 种子数据 + V3 新增「监控大屏」菜单 = 3 个脚本
assert_eq!(first_count, 3, "primary 应执行 V1、V2、V3 三个脚本");
// 第二次启动：脚本已存在且校验和一致 → 全部跳过
assert_eq!(second_count, first_count, "重复启动不应新增迁移记录");
// 校验和确实被记录下来了
assert_eq!(checksum.len(), 64, "checksum 应该是 64 位十六进制 SHA-256");
```

### 5.8 实操：新增一个字段的标准步骤

**场景**：要给 `sys_user` 加一个字段 `employee_no`（工号）。

**第 1 步：建脚本文件**

```text
backend/migrations/sqlite/primary/V4__add_user_employee_no.sql
```

文件名规则：`V` + 版本号 + `__` + 描述 + `.sql`。
**版本号必须比现有最大的（V3）大**，且不能重复。

**第 2 步：写增量 SQL**

```sql
-- ============================================================================
-- V4__add_user_employee_no.sql —— 主数据源（primary / SQLite）增量迁移
--
-- 【为什么是 V4 而不是改 V1？】
--   Flyway 风格的迁移脚本一旦执行过就永远不允许修改（启动时会校验 checksum）。
--
-- 【本次变更内容】
--   给 sys_user 加一个「工号」字段。
--   SQLite 不支持一条 ALTER TABLE 同时加多个带约束的列，
--   所以每列一条 ALTER TABLE。
-- ============================================================================

ALTER TABLE sys_user ADD COLUMN employee_no TEXT;
```

**第 3 步：如果 MySQL/Postgres 也需要**，在对应目录建**同版本号**的脚本：

```text
backend/migrations/mysql/primary/V4__add_user_employee_no.sql
backend/migrations/postgres/primary/V4__add_user_employee_no.sql
```

> 契约第 3.2 节明确写：「`migrations` 目录**不区分数据源与引擎**，即 `backend/migrations/<engine>/<datasource>/V*.sql`；
> 同一 `V` 版本号在多个引擎目录下表示『同一逻辑版本』」。

**第 4 步：重启服务**

```powershell
cd backend
cargo run
```

**第 5 步：看日志**

```text
INFO 迁移执行完成 datasource=primary script=V4__add_user_employee_no.sql version=4
INFO 迁移完成 datasource=primary applied=1 skipped=3
```

**第 6 步：验证**

```powershell
sqlite3 backend/data/primary.db "SELECT version, description, checksum FROM flyway_schema_history ORDER BY version;"
sqlite3 backend/data/primary.db "PRAGMA table_info(sys_user);"
```

**第 7 步：改 Rust 代码**
在 `backend/src/repository/user.rs` 里把新列加进 `SELECT` 和 `UserRow` 结构体。

> ⚠️ 顺序很重要：**先写迁移脚本，再改 Rust 代码**。
> 反过来的话（先改 Rust 再写脚本），重启时会因为列不存在而报 `column not found`。

### 5.9 绝对不要修改已执行过的脚本

**这是本项目最重要的一条数据库纪律。**

**后果**：改完旧脚本后重启，服务**拒绝启动**，报：

```text
迁移校验失败：脚本 V1__init_schema.sql 的内容与已执行版本不一致
（历史 checksum=abc123...，当前 checksum=def456...）。
已执行的迁移不允许修改，请新增一个版本号。
```

**为什么这是好设计？**
用 `backend/src/db/migrate.rs:290` 的原话：

> 如果允许继续，环境 A 用新脚本、环境 B 用老脚本，同样的「版本号」在两个环境里其实是两套结构，排查问题会非常痛苦。

**「已经执行过的脚本」意味着什么？**
意味着**某些数据库已经按它建过表了**。
改它不会让那些数据库「自动变成新样子」——只会在新环境里生效，制造分叉。

**正确做法**：**永远新增版本号**。

本项目的 `V3__add_screen_menu.sql` 就是活教材——
它**没有**去改 `V2__init_data.sql` 里写死的 `sort_order`，
而是新增一条 `UPDATE sys_menu SET sort_order = 4 WHERE id = 8;`
把「示例页面」顺延到第 4 位（`backend/migrations/sqlite/primary/V3__add_screen_menu.sql:29`）。

> **紧急情况怎么办？** 万一已经改了旧脚本并提交了：
> 1. **首选**：改回去（`git checkout` 旧版本），另建新版本号；
> 2. **如果必须保留改动**：手工修数据库 —— 把 `flyway_schema_history` 里那一行的
>    `checksum` 改成新值（**仅限本地开发库**，生产环境绝不能这么做）；
> 3. 实在没法改历史表，就手工建表 + 手工插一条历史记录（**风险最高，慎用**）。

### 5.10 多数据源的独立迁移历史

**是什么**：每个数据源有**自己的** `flyway_schema_history` 表（在各自的数据库文件里）。

**看效果**：

```powershell
sqlite3 backend/data/primary.db   "SELECT version, script FROM flyway_schema_history ORDER BY version;"
# 1|V1__init_schema.sql
# 2|V2__init_data.sql
# 3|V3__add_screen_menu.sql

sqlite3 backend/data/analytics.db "SELECT version, script FROM flyway_schema_history ORDER BY version;"
# 1|V1__init_operation_log.sql
```

**为什么必须独立？**
因为两个库的**版本号语义完全不同**：
`primary` 的 V2 是「种子数据」，`analytics` 的 V2 会是「别的日志表结构」。
如果共用一张历史表，就会出现「V2 已执行 → analytics 的 V2 被跳过 → analytics 的表根本没建」这种灾难。

**代码上怎么保证？**
`run_migrations(ds)` 是**按数据源调用**的（`backend/src/lib.rs:56`），
每个数据源各自建历史表、各自扫目录、各自算计划。
`backend/src/db/pool.rs:267` 里 `migrations_dir = migrations_root.join(&cfg.migrations)`
把迁移目录和数据源一一对应。

**启动时的循环**（`backend/src/lib.rs:48`）：

```rust
for name in registry.names() {
    let Some(ds) = registry.get(&name) else { continue; };
    if !ds.run_migrations {
        tracing::info!(datasource = %name, "该数据源未开启自动迁移，跳过");
        continue;
    }
    let report = db::migrate::run_migrations(ds).await?;
    tracing::info!(datasource = %name, applied = report.applied.len(), skipped = report.skipped.len(), "迁移完成");
}
```

> `registry.names()` 返回**按字母排序**的名字（`backend/src/db/pool.rs:140`），
> 保证日志输出顺序稳定（`analytics` 总是排在 `primary` 前面）。

### 5.11 本项目的真实迁移历史

| 版本 | 文件 | 内容 | 数据源 |
| --- | --- | --- | --- |
| V1 | `sqlite/primary/V1__init_schema.sql` | 建 9 张表 + 4 条索引 | primary |
| V2 | `sqlite/primary/V2__init_data.sql` | 种子数据：3 部门 / 2 角色 / 3 用户 / 9 菜单 + 24 按钮 / 29 条角色授权 / 2 字典类型 / 4 字典项 / 3 参数 | primary |
| V3 | `sqlite/primary/V3__add_screen_menu.sql` | 新增「监控大屏」菜单（id=10）+「示例页面」排序顺延 | primary |
| V1 | `sqlite/analytics/V1__init_operation_log.sql` | 建 `operation_log` 表 + 2 条索引 | analytics |
| V1 | `mysql/primary/V1__init_schema.sql` | 同 V1 结构，MySQL 语法 | primary（MySQL） |
| V1 | `postgres/primary/V1__init_schema.sql` | 同 V1 结构，Postgres 语法 | primary（Postgres） |

**V2 种子数据里最值得注意的一点**：
密码存的是 **Argon2id PHC 字符串**，不是明文：

```sql
VALUES (1, 'admin', '$argon2id$v=19$m=19456,t=2,p=1$0nB23QcguM15zotscBXm1g$zXYOWdAvg7ZVTpwmxf+zl1CnoPOMN/D0eSmYTN5fz64', ...);
```

明文密码（`admin123456`）只写在 `backend/README.md` 里。

> ⚠️ **想改种子密码怎么办？**
> **不能改 V2**（checksum 会对不上）。
> 正确做法：用 `PUT /api/users/{id}/password` 接口改，或者新增 `V4__reset_admin_password.sql`。
> 后端 README 第 2 节有「重新生成密码哈希」的完整步骤（写个 `examples/gen_hash.rs`）。

---

## 6. 多数据源配置

### 6.1 `datasources.toml` 逐字段

**源文件**：`backend/config/datasources.toml`

```toml
# 默认数据源名称
default = "primary"

# 主库：业务表（用户、角色、菜单、字典、参数）
[primary]
kind = "sqlite"                       # sqlite | mysql | postgres
url = "sqlite://./data/primary.db"    # sqlite 时也允许直接写 "./data/primary.db"
migrations = "sqlite/primary"        # 迁移脚本目录（相对 backend/migrations/）
run_migrations = true                 # 启动时是否自动执行迁移
max_connections = 10

# 分析库：操作日志表（演示跨数据源读写）
[analytics]
kind = "sqlite"
url = "sqlite://./data/analytics.db"
migrations = "sqlite/analytics"
run_migrations = true
max_connections = 5
```

| 字段 | 类型 | 默认值 | 做什么 + 为什么 |
| --- | --- | --- | --- |
| `default` | String | 第一个数据源的名字 | **默认数据源名**。业务表（用户/角色/菜单…）都在这里。`registry.primary()` 拿的就是它 |
| `kind` | String | **必填** | 引擎类型：`sqlite` / `mysql` / `postgres`。决定用哪套迁移目录、哪种 DDL 语法、占位符要不要改写 |
| `url` | String | **必填** | 连接串。SQLite 时是文件路径（可带 `sqlite://` 前缀）；MySQL 是 `mysql://user:pass@host:3306/db`；Postgres 是 `postgres://user:pass@host:5432/db` |
| `migrations` | String | `""` | 迁移脚本目录，**相对 `backend/migrations/`**。约定是 `<引擎>/<数据源名>` |
| `run_migrations` | bool | `true` | 启动时是否自动执行迁移。设成 `false` 可以让服务只连库不建表（对接已有的、由别的工具管理的库时用） |
| `max_connections` | u32 | `10` | 连接池最大连接数。SQLite 是**单写者**，连接太多也没用，反而增加锁竞争 |

**解析代码**（`backend/src/config.rs:130` 的 `load_datasources`）：

```rust
// `default = "primary"` 指定默认数据源；缺省时用第一个数据源的名字。
let default_name = table.get("default").and_then(|v| v.as_str())
    .map(|s| s.to_string()).unwrap_or_default();

for (name, item) in table.iter() {
    // `default` 不是数据源，跳过。
    if name == "default" { continue; }
    // ...
}
```

**TOML 的「一张表 + 若干子表」结构**，用 `toml::Value` 手动遍历，
好处是**读者一眼就能看懂每个数据源需要哪几个字段**（`backend/src/config.rs:128` 的注释）。

**校验**（`backend/src/config.rs:189`）：

```rust
if !configs.iter().any(|c| c.name == default_name) {
    return Err(AppError::BadRequest(format!(
        "default = \"{default_name}\" 指向的数据源不存在"
    )));
}
```

**空配置也会报错**（`backend/src/config.rs:178`）：「数据源配置为空，至少要配置一个数据源」。

### 6.2 新增一个数据源的完整步骤

**场景**：加一个 `report` 数据源（先用 SQLite）。

**第 1 步：加 TOML 段**

```toml
[report]
kind = "sqlite"
url = "sqlite://./data/report.db"
migrations = "sqlite/report"
run_migrations = true
max_connections = 5
```

**第 2 步：建迁移目录和脚本**

```text
backend/migrations/sqlite/report/V1__init_report.sql
```

```sql
CREATE TABLE IF NOT EXISTS report_daily (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    report_no  TEXT NOT NULL,
    amount     INTEGER NOT NULL DEFAULT 0,
    created_at TEXT
);
```

> **注意**：`migrations` 字段的值必须和**目录名完全一致**（`sqlite/report` ↔ `migrations/sqlite/report/`）。
> 不一致的话启动时会报「迁移目录不存在：xxx」（`backend/src/db/migrate.rs:242`）。

**第 3 步：重启**

```powershell
cd backend
cargo run
```

**第 4 步：验证**

```text
INFO 迁移完成 datasource=report applied=1 skipped=0
```

```powershell
sqlite3 backend/data/report.db "SELECT version, script FROM flyway_schema_history;"
```

**代码侧怎么用？**

```rust
// 按名字取
let Some(report) = state.registry.get("report") else {
    return Err(AppError::BadRequest("未配置 report 数据源".to_string()));
};
let sql = report.sql("SELECT COUNT(*) FROM report_daily");
let row = sqlx::query(&sql).fetch_one(&report.pool).await?;
let count: i64 = row.try_get(0)?;
```

> **完全不用改 `bootstrap`、不用改连接池代码**——这就是「配置化多数据源」的价值。
> 契约第 12 节联调第 2 条验收的就是这个。

### 6.3 `kind` 支持哪些值

**解析代码**（`backend/src/db/pool.rs:39`）：

```rust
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
```

| 写的值 | 解析成 | 说明 |
| --- | --- | --- |
| `sqlite` / `sqlite3` | `DbKind::Sqlite` | |
| `mysql` / `mariadb` | `DbKind::MySql` | MariaDB 兼容 MySQL 协议 |
| `postgres` / `postgresql` | `DbKind::Postgres` | |
| 其它 | **报错** | 「不支持的数据库类型：xxx」 |

**注意**：解析会 `trim()` + 转小写，所以 `" MySQL "`、`"mysql"`、`"MySQL"` 都一样。

### 6.4 SQLite 的路径约定

**是什么**：`kind = "sqlite"` 时，`url` 会去掉前缀，剩下的部分当作**相对 backend 目录**的路径。

**代码**（`backend/src/db/pool.rs:188`）：

```rust
pub fn resolve_sqlite_path(url: &str) -> PathBuf {
    let raw = url
        .trim()
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite3://")
        .trim_start_matches("sqlite:");

    let path = Path::new(raw);
    if is_absolute_path(raw) {
        return path.to_path_buf();
    }
    crate::config::backend_dir().join(path)
}
```

**为什么相对 backend 目录？**
用 `backend/src/config.rs:90` 的解释：

> 为什么用 `CARGO_MANIFEST_DIR`：它是编译期写死的 Cargo.toml 所在目录，这样无论你从哪个工作目录启动程序，`./data/primary.db` 都能稳定落到 backend/data 下。

**前缀剥离是「按顺序 try」的**，所以这几种写法都等价：

```text
sqlite://./data/primary.db
sqlite3://./data/primary.db
sqlite:./data/primary.db
./data/primary.db
```

**最终落到**：`backend/data/primary.db`

**父目录会自动创建**（`backend/src/db/pool.rs:231`）：

```rust
if let Some(parent) = path.parent() {
    std::fs::create_dir_all(parent).map_err(|e| {
        AppError::BadRequest(format!("创建 SQLite 数据目录失败（{}）：{e}", parent.display()))
    })?;
}
```

> 为什么要建？因为 **SQLite 不会自动创建目录**。
> 第一次启动如果 `data/` 不存在，会直接报 `unable to open database file`。

**连接串生成**（`backend/src/db/pool.rs:210`）：

```rust
pub fn sqlite_url(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    format!("sqlite:{normalized}?mode=rwc")
}
```

两个细节：

- 用 `sqlite:` 而不是 `sqlite://`——带 `//` 时 URL 解析器会把 `C:` 当成**主机名**而报错；
- `mode=rwc` 表示「**r**ead-**w**rite-**c**reate」，不存在就创建。

### 6.5 ⚠️ 踩坑：`Path::is_absolute()` 是**平台相关**的

**这是本项目在 CI 上真实抓到的缺陷**，非常值得学。

**问题**（根目录 `README.md` 的「联调时发现并已修复的 6 个真实缺陷」表格）：

> **SQLite 路径跨平台解析不一致** | 本地 Windows 全绿，CI 的 ubuntu 上 `sqlite路径去掉前缀并相对backend目录` 测试失败：`/opt/app/backend/C:/tmp/x.db`
> | `Path::is_absolute()` 的行为**依赖运行平台**——Windows 认为 `C:/...` 是绝对路径，Linux 认为不是，于是被当成相对路径拼到 backend 目录后面
> | 新增跨平台一致的 `is_absolute_path()`：额外识别 Windows 盘符与 Unix 根路径，让同一份 `datasources.toml` 在任何平台上解析结果相同

**问题细节**：

| 平台 | `Path::new("C:/tmp/x.db").is_absolute()` | 结果 |
| --- | --- | --- |
| Windows | `true` | 原样使用 ✅ |
| Linux | **`false`** | 拼成 `/opt/app/backend/C:/tmp/x.db` ❌ 谁也打不开 |

**解法**（`backend/src/db/pool.rs:162`）：

```rust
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
    raw.starts_with('/')
}
```

**它比平台原生判断多认了两种形式**：

| 形式 | Windows 原生 | Linux 原生 | `is_absolute_path` |
| --- | --- | --- | --- |
| `/data/x.db` | ❌（有根无盘符） | ✅ | ✅ **统一认定** |
| `C:/tmp/x.db` | ✅ | ❌ | ✅ **统一认定** |
| `C:\tmp\x.db` | ✅ | ❌ | ✅ **统一认定** |

**为什么 Unix 根路径在 Windows 上也要算绝对路径？**
因为 `/data/x.db` 在 Windows 上指向「当前盘符的根目录」，**语义上本来就是绝对的**。
统一认定后，「同一份 `datasources.toml` 在任何平台上解析结果相同」。

**单元测试**（`backend/src/db/pool.rs:481`）：

```rust
#[test]
fn sqlite路径去掉前缀并相对backend目录() {
    let path = resolve_sqlite_path("sqlite://./data/primary.db");
    assert!(path.is_absolute());

    // Windows 盘符形式的绝对路径原样保留。
    // 这一条必须跨平台一致：以前直接用 Path::is_absolute()，
    // 在 Linux 上 `C:/tmp/x.db` 会被误判成相对路径、拼到 backend 目录后面，
    // 变成 `/opt/app/backend/C:/tmp/x.db` 这种打不开的路径。
    // 这是 GitHub Actions（ubuntu-latest）跑测试时抓到的真实缺陷。
    let abs = PathBuf::from("C:/tmp/x.db");
    assert_eq!(resolve_sqlite_path(&abs.to_string_lossy()), abs);
}
```

> **教训**：`Path::is_absolute()` 是**平台相关函数**。
> 在 Windows 上跑绿的代码，到 Linux 上可能行为不同。
> **CI 的价值就在这里——它给你一台「你没在本地用过的操作系统」。**
> 凡是「配置文件里的路径怎么解释」这类逻辑，都要有跨平台测试。

---

## 7. 性能与排错

### 7.1 `EXPLAIN QUERY PLAN` 怎么看

**是什么**：让数据库**打印出它打算怎么执行这条 SQL**，而不是真的执行。

**三种引擎的写法**：

| 引擎 | 语法 |
| --- | --- |
| SQLite | `EXPLAIN QUERY PLAN SELECT ...;` |
| MySQL | `EXPLAIN SELECT ...;` |
| PostgreSQL | `EXPLAIN (COSTS OFF) SELECT ...;` 或 `EXPLAIN ANALYZE SELECT ...;` |

**SQLite 的输出怎么读**：

```sql
EXPLAIN QUERY PLAN SELECT u.id, u.username FROM sys_user u WHERE u.status = 1;
```

```text
QUERY PLAN
-----------
SEARCH sys_user USING INDEX sqlite_autoindex_sys_user_1 (status=?)
```

| 输出关键词 | 含义 | 好还是坏 |
| --- | --- | --- |
| `SCAN 表` | **全表扫描**——一行一行看 | ⚠️ 数据量大时慢 |
| `SEARCH 表 USING INDEX 索引名` | **用了索引** | ✅ 好 |
| `SEARCH 表 USING COVERING INDEX` | 用了索引，**而且索引里就有全部需要的列**（不用回表） | ✅✅ 最好 |
| `USING TEMP B-TREE FOR ORDER BY` | 排序时用了临时 B-tree | ⚠️ 说明没走索引排序 |

**本项目可以这样查**（用 sqlite3 命令行）：

```powershell
sqlite3 backend/data/primary.db "EXPLAIN QUERY PLAN SELECT id, username FROM sys_user WHERE username = 'admin';"
```

> ✅ `sys_user.username` 上有 UNIQUE 约束，SQLite 会自动建一个索引
> （`sqlite_autoindex_sys_user_1`），所以按账号查是走索引的。

### 7.2 索引的原理与本项目该建哪些

**是什么**：索引是一个**排好序的额外数据结构**（B-tree），
让数据库能「先查目录，再取数据」，而不是「一行一行看」。

**为什么索引能加速？**

```text
没有索引：全表扫描  →  读 100 万行  →  找到那一行      （O(n)）
有索引：  查 B-tree   →  定位到叶子节点 → 读 1 行      （O(log n)）
```

**索引不是越多越好**：每个索引都会**拖慢写入**（INSERT/UPDATE/DELETE 要维护索引）
并**占磁盘空间**。所以只给「查得多」或「关联得多」的列建索引。

**本项目已建的索引**（`backend/migrations/sqlite/primary/V1__init_schema.sql:150`）：

| 索引 | 列 | 服务于哪条查询 |
| --- | --- | --- |
| `idx_sys_user_username` | `sys_user(username)` | 登录、按账号查 |
| `idx_sys_user_dept` | `sys_user(dept_id)` | 按部门筛用户（`WHERE u.dept_id = ?`） |
| `idx_sys_menu_parent` | `sys_menu(parent_id)` | 查子菜单（`WHERE parent_id = ?`）、建路由树 |
| `idx_sys_dict_item_type` | `sys_dict_item(dict_type)` | 按类型取字典项（下拉框） |

**UNIQUE 约束自动产生的索引**（不用手动建）：

| 表 | 列 | 来源 |
| --- | --- | --- |
| `sys_user` | `username` | `TEXT NOT NULL UNIQUE` |
| `sys_role` | `role_code` | `TEXT NOT NULL UNIQUE` |
| `sys_dict_type` | `dict_type` | `TEXT NOT NULL UNIQUE` |
| `sys_config` | `config_key` | `TEXT NOT NULL UNIQUE` |

**关联表的联合主键也自带索引**（而且是**复合索引**，左前缀可用）：

| 表 | 主键 | 能加速的查询 |
| --- | --- | --- |
| `sys_user_role` | `(user_id, role_id)` | `WHERE user_id = ?`（查用户角色）、`WHERE role_id = ?`（查角色用户） |
| `sys_role_menu` | `(role_id, menu_id)` | `WHERE role_id = ?`、`WHERE menu_id = ?` |

> 这就是为什么关联表**必须**把两个列都放进联合主键：
> `sys_user_role` 的主键顺序是 `(user_id, role_id)`，
> 所以「按 user_id 查」能走主键索引；「按 role_id 查」也能走（SQLite 会为联合主键建一个
> **额外的、以 role_id 为首列的索引**，因为联合主键不满足「role_id 单独唯一」）。
>
> 关联表的查询频率很高，建议加显式索引（MySQL 版本已经加了：`KEY idx_sys_user_dept` 风格；
> SQLite 版本靠联合主键自动覆盖）。

**还该建但目前没建的索引**（数据量上来后考虑）：

| 表 / 列 | 为什么 |
| --- | --- |
| `sys_role_menu(menu_id)` | 「删除菜单时清理授权」用；SQLite 下联合主键不保证单独按 menu_id 快查 |
| `sys_user_role(role_id)` | 「角色详情里列出所有用户」用 |
| `sys_dict_item(dict_type, status)` | 复合索引，同时覆盖类型过滤与状态过滤 |
| `sys_menu(status, sort_order)` | 「取启用菜单并排序」用 |

> ⚠️ 但在**迁移脚本里加索引 = 加一个新版本**（V4、V5…），
> 不能回头改 V1。

### 7.3 索引什么时候会失效

**是什么**：写了索引但数据库**不用**它，常见原因有以下几种。

| 场景 | 例子 | 为什么失效 |
| --- | --- | --- |
| **对索引列做运算/函数** | `WHERE DATE(created_at) = '2026-01-01'` | 索引里存的是原始值，算完之后对不上 |
| **前导通配符** | `WHERE username LIKE '%admin'` | 不知道前缀，只能全表扫 |
| **隐式类型转换** | `WHERE username = 123`（列是 TEXT） | SQLite 要把列的每一行转成数字才能比较 |
| **OR 的一侧没索引** | `WHERE username = 'a' OR nickname = 'b'` | `nickname` 没索引 → 整条都用不上 |
| **`NOT IN` / `!=` / `IS NOT NULL`** | `WHERE status != 1` | 通常走全表扫更划算 |
| **排序方向与索引相反** | 索引是 ASC，查询 `ORDER BY col DESC` | 有时能反向扫描，有时不能 |
| **统计信息过期** | 大量写入后 | 优化器误判成本 |
| **优化器认为全表扫更便宜** | 小表 | 正常的、有益的决策 |

**本项目最典型的失效点：关键字搜索**。

```sql
WHERE (? = '' OR u.username LIKE ? OR u.nickname LIKE ?)
```

`like_pattern` 生成的是 `%关键词%`（`backend/src/models/common.rs:67`），
**前导 `%` 用不上索引**。
而且 `OR` 的两侧还都带条件，数据库很难优化。

> **什么时候会明显变慢？** 表小（几千行）时无所谓，SQLite 全表扫描也就几毫秒。
> 等表到几十万行才会痛。
>
> **真要优化时的思路**（本项目未做）：改成前缀匹配 `关键词%`（能走索引），
> 或者引入 SQLite 的 FTS5 全文检索模块，或者上 Elasticsearch。

### 7.4 N+1 查询问题及其解法

**是什么**：查一次列表得到 N 条数据，然后**对每条数据再查一次**，于是发了 N+1 条 SQL。

**反面例子（本项目的反面教材是假设，不是现状）**：

```rust
// ❌ 1 条查用户 + N 条查部门
let users = query_users().await?;           // 1 条 SQL
for user in users {
    let dept = query_dept(user.dept_id).await?;  // N 条 SQL！
}
```

**用户量 1000 时 = 1001 条 SQL**。每次都要走网络（即使本地也是函数调用 + 锁竞争），
响应时间会线性爆炸。

**本项目是怎么避免的？**
**用 JOIN 一次查完**（`backend/src/repository/user.rs:85`）：

```sql
SELECT u.id, u.username, ..., d.dept_name AS dept_name
FROM sys_user u LEFT JOIN sys_dept d ON d.id = u.dept_id
```

**一次 JOIN 拿到「用户 + 部门名」，零 N+1。**

**另一个例子**（`backend/src/repository/role.rs:82` 的相关子查询）：

```sql
SELECT r.id, ..., (SELECT COUNT(*) FROM sys_user_role ur WHERE ur.role_id = r.id) AS user_count
FROM sys_role r ...
```

这**看起来**像 N+1（每个角色算一次 count），但它是**在数据库内部**完成的：
数据库只发一条 SQL，内部用索引查，**没有网络往返**。
这是「相关子查询」和「N+1」的本质区别。

**解法汇总**：

| 解法 | 说明 |
| --- | --- |
| **JOIN** | 最常用。一次性把关联数据「拉平」 |
| **批量 IN** | `WHERE id IN (?, ?, ?, ...)`，一次查一批 |
| **相关子查询** | 在 SQL 内部完成，无网络往返 |
| **数据加载器 / 预加载** | 先把主表全部查出来，再按 id 分组查关联表，在内存里拼 |
| **缓存** | 把「几乎不变」的数据（如菜单树）缓存起来 |

### 7.5 「查询慢」的排查顺序

**按这个顺序走，不要跳步**：

```text
① 先确认「慢」是真的
   ├─ 是不是网络慢？（前端 → 后端）
   ├─ 是不是某个特定参数触发的？（比如 keyword 有值 vs 没值）
   └─ 是不是第一次请求慢、后面快？（→ 缓存问题）
        │
        ▼
② 看 SQL 有没有走索引
   └─ EXPLAIN QUERY PLAN（见 7.1）
        ├─ SCAN 全表扫描 → 问题在这条 SQL
        └─ SEARCH USING INDEX → 索引没问题，看 ③
        │
        ▼
③ 看是不是「数据量大了」的问题
   ├─ 数据量：SELECT COUNT(*) FROM 表;
   ├─ 返回行数：是不是忘了加 LIMIT？
   └─ 深分页：OFFSET 是不是很大？（→ 换键集分页）
        │
        ▼
④ 加索引 / 改 SQL
   ├─ 该加索引的加索引（新迁移脚本！）
   ├─ 该 JOIN 的 JOIN
   └─ 该分页的分页
        │
        ▼
⑤ 还是慢 → 加缓存
   ├─ 菜单树、字典项、参数配置这类「几乎不变」的数据最适合缓存
   └─ 本项目目前**没有接 Redis**，是已知的未实现项（README 有列）
```

**本项目里「几乎不变、很适合缓存」的数据**：

| 数据 | 变化频率 | 缓存难度 |
| --- | --- | --- |
| `sys_menu` 全部启用菜单 | 极低（只在管理页改动） | 低 |
| `sys_dict_item` | 低 | 低 |
| `sys_config` | 低 | 低 |

**本项目的现状**：**没有缓存层**（README 的「未实现」列表里有 `Redis 缓存`）。
当前的做法是「菜单树每次请求现查」，因为菜单量小（不到 40 行），查一次也就零点几毫秒。

### 7.6 SQLite 锁等待 / `database is locked`

**是什么**：SQLite 同时只能有一个写事务。
当一个连接想写、锁被别人占着时，就会出现锁等待或 `database is locked` 错误。

**常见原因**：

| 原因 | 现象 | 解法 |
| --- | --- | --- |
| **两个连接同时开始写事务** | 偶发 `database is locked` | 缩短事务；避免长事务 |
| **进程被 kill，锁没释放** | 数据库文件被锁住 | SQLite 有锁文件机制，一般会自动恢复 |
| **网络文件系统（NFS）上的 SQLite** | 频繁锁错误 | ❌ **不要把 SQLite 放 NFS 上** |
| **WAL 模式下长事务** | 写不进去 | WAL 也只允许一个写者 |
| **连接池开太大** | 锁竞争加剧 | 减小 `max_connections` |

**本项目的实际情况**：

- `primary` 的 `max_connections = 10`，`analytics` 的 `max_connections = 5`；
- 写操作都很短（一条 INSERT/UPDATE）；
- `busy_timeout = 5000ms`（SQLx 默认），偶发竞争会**等待 5 秒**而不是立刻报错；
- 操作日志写 `analytics`、业务写 `primary`，**分库隔离了锁竞争**。

**排查步骤**：

```powershell
# 1. 看当前 journal_mode（DELETE 还是 WAL）
sqlite3 backend/data/primary.db "PRAGMA journal_mode;"

# 2. 看 busy_timeout
sqlite3 backend/data/primary.db "PRAGMA busy_timeout;"

# 3. 看有没有 WAL 的副产物文件（-wal / -shm）
Get-ChildItem backend/data/
```

**如果真的遇到锁错误，按这个顺序处理**：

1. **先确认不是长事务**——把事务范围缩小（不要在事务里做网络请求、文件 IO）；
2. **减小 `max_connections`**——SQLite 单写者，10 条连接写不进去；
3. **开启 WAL**——但受限于 `Any` 驱动（见第 3.5 节），需要改架构；
4. **换 MySQL / PostgreSQL**——真正的解法。

---

## 8. 数据库安全

### 8.1 为什么生产环境不能用 SQLite

**是什么**：SQLite 是一个**嵌入式**数据库——它不是一个服务器，而是一个库文件。
应用直接读写这个文件。

| 问题 | 后果 |
| --- | --- |
| **单写者限制** | 全库同时只能有一个写事务。并发写入会排队甚至 `database is locked` |
| **单文件** | 数据库就是一个文件。备份 = 拷贝文件；文件损坏 = 数据全没；没法做「读写分离」 |
| **没有权限体系** | SQLite 只有**文件权限**。没有「某用户只能看某表」的概念，数据库文件被拷走 = 数据全泄露 |
| **没有网络协议** | 远程访问要靠共享文件夹（NFS），而 **NFS 上的 SQLite 容易损坏** |
| **没有审计/复制/高可用** | 主从复制、故障转移、在线备份都得自己造 |
| **SQLite 文件是明文** | 密码哈希在文件里，但**其他业务明文**也在文件里；拿到文件 = 拿到全部数据 |

**本项目的定位**：
SQLite 是**开发/演示/单机工具**的合理选择。
本项目 README 明确写了这是一个**教学项目**，生产部署（Nginx 反代、TLS、进程守护）都还没配。

**什么情况下可以继续用 SQLite？**

| 场景 | 行不行 |
| --- | --- |
| 本地开发、教学演示 | ✅ 完全够用 |
| 单机、单用户的桌面工具 | ✅ |
| 读多写少的内部系统（每天几百次写） | ✅ 可行 |
| 高并发写入（每秒上千次写） | ❌ |
| 多用户、权限敏感的系统 | ❌ |
| 需要高可用 / 读写分离 / 在线扩容 | ❌ |

### 8.2 MySQL / PostgreSQL 的最小加固清单

> ⚠️⚠️ **重要声明**
> **本项目在 MySQL 8 / PostgreSQL 上尚未实测。**
> `backend/migrations/mysql/**` 与 `backend/migrations/postgres/**` 只是**按各引擎语法编写**的脚本，
> 本机没有这两种数据库的实例。根目录 README 的「未验证 / 已知限制」第一条就写着：
> 「MySQL / PostgreSQL 引擎下的迁移脚本与业务 SQL **未在真实数据库上跑过**」。
> `backend/README.md` 第 7 节也重复了同样的声明。
>
> 下面的清单是**通用最佳实践**，不是「本项目已经做到的」。
> 真要上生产，请先按本清单检查，再在真实实例上跑一遍本项目的测试。

**清单 1：账号与权限最小化**

```sql
-- ❌ 绝对不要：应用用 root 跑
-- ✅ 应用专用账号，只给它需要的库
CREATE USER 'app'@'10.%' IDENTIFIED BY '<强随机密码>';
GRANT SELECT, INSERT, UPDATE, DELETE ON mcode.primary.* TO 'app'@'10.%';
-- 不要给 DROP / ALTER：应用不该改表结构（改表结构是迁移工具的活）
```

**清单 2：强制 TLS 加密连接**

```text
MySQL:    mysql://app:pass@host:3306/db?ssl-mode=REQUIRED
Postgres: postgres://app:pass@host:5432/db?sslmode=require
```

**清单 3：密码不在代码/配置里**

- 用环境变量或密钥管理服务注入；
- **不要**把密码写进 `datasources.toml` 提交到 Git；
- 本项目的 `datasources.toml` 里 SQLite 不需要密码，但 MySQL/Postgres 的 url 里**会包含密码**——
  生产环境建议加 `.gitignore` 规则或用环境变量占位。

**清单 4：审计与慢查询日志**

| 引擎 | 关键参数 |
| --- | --- |
| MySQL | `slow_query_log = ON`、`long_query_time = 1`、general log（临时排查用） |
| Postgres | `log_min_duration_statement = 1000`、`log_statement` |

**清单 5：备份策略**

| 维度 | 建议 |
| --- | --- |
| 频率 | 每天全量 + 每小时增量（或用 WAL/归档模式） |
| 存放 | **异地**、**加密**、**定期演练恢复** |
| 校验 | 备份后做一次恢复演练——没演练过的备份等于没有备份 |

**清单 6：最小化暴露面**

- 数据库只监听内网地址（`bind-address = 127.0.0.1` 或内网 IP）；
- 不把 3306 / 5432 直接暴露到公网；
- 容器/云主机用安全组限制来源 IP。

**清单 7：字符集与排序规则（MySQL 特别要注意）**

```sql
-- 本项目的 MySQL 脚本里已经写了
ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;
```

`utf8mb4` 才是真正的 UTF-8（`utf8` 在 MySQL 里只有 3 字节，存不了 emoji）。
**排序规则**决定了 `LIKE` 大小写敏感性（见第 2.3 节的对照表）——
如果希望搜索不区分大小写，用 `_ci` 后缀；如果希望区分，用 `_bin`。

**清单 8：Postgres 特别提醒**

- 密码用 `scram-sha-256`（PG 14+ 默认），不要用 `md5`；
- `pg_hba.conf` 里限制来源 IP；
- 定期 `VACUUM ANALYZE` 维护统计信息（否则优化器可能选错计划）。

**清单 9：迁移纪律不变**

无论换哪种数据库，下面这几条**完全不变**：

1. 表结构**只能**通过迁移脚本改；
2. 已执行的脚本**绝不修改**（本项目的 checksum 机制与引擎无关）；
3. 每个脚本**独立事务**；
4. 迁移在**监听端口之前**完成。

---

## 「想改 X 该动哪里」对照表

| 你想做的事 | 要改的文件（按顺序） | 关键点 |
| --- | --- | --- |
| **给某张表加一个字段** | ① `backend/migrations/sqlite/primary/V{n}__{描述}.sql`（新建）<br>② `backend/src/repository/{表}.rs`（SELECT 列表 + 结构体）<br>③ MySQL/Postgres 需要的话，同版本号的脚本也建一份 | **绝不能改 V1**；先写脚本再改代码 |
| **加一个新表** | ① 新建 `V{n}__create_{表名}.sql`<br>② `backend/src/repository/{表}.rs`（新建）<br>③ `backend/src/models/{表}.rs`（新建 DTO）<br>④ `backend/src/service/{表}.rs` + `backend/src/routes/{表}.rs` | 表名/字段名要同步更新 `CONTRACT.md` 第 4 节 |
| **改某条查询的 SQL** | `backend/src/repository/{表}.rs` | 用 `?` 占位符 + `.bind()`；**绝不字符串拼接用户输入** |
| **改查询的筛选条件** | `backend/src/repository/{表}.rs`（SQL）+ `backend/src/models/{表}.rs`（`XxxQuery` 结构体） | 用「哨兵值」技巧，不要拼 SQL |
| **改分页行为**（每页条数上限） | `backend/src/models/common.rs` 的 `impl_paged!` 宏 | `limit()` 里的 `clamp(1, 200)` |
| **改表清单 / ER 关系** | `CONTRACT.md` 第 4 节（**唯一事实来源**）+ 对应迁移脚本 | 契约先改，代码后跟 |
| **加一个数据源** | ① `backend/config/datasources.toml`（加一段）<br>② `backend/migrations/{引擎}/{数据源}/V1__xxx.sql` | 代码**不用改**；重启生效 |
| **改数据源默认值 / 连接池大小** | `backend/config/datasources.toml` | `default` 必须指向已存在的数据源名 |
| **改 SQLite 文件位置** | `backend/config/datasources.toml` 的 `url` | 相对路径**永远相对于 backend 目录** |
| **改占位符改写规则** | `backend/src/db/pool.rs` 的 `rewrite_placeholders` | 改完必须补 `db::pool::tests` 的单元测试 |
| **改迁移命名规则** | `backend/src/db/migrate.rs` 的 `parse_script_name` | 改名 = 破坏向后兼容，要慎之又慎 |
| **改 checksum 算法** | `backend/src/db/migrate.rs` 的 `compute_checksum` | ⚠️ 会让**所有**已部署环境的 checksum 对不上而拒绝启动 |
| **改历史表结构** | `backend/src/db/migrate.rs` 的 `history_table_ddl` | 同上，且历史表是**每个数据源各一张** |
| **加索引** | 新建 `V{n}__add_index.sql` | 不能改 V1；索引不是越多越好 |
| **加缓存** | ① `backend/Cargo.toml`（加 redis 依赖）<br>② `backend/src/repository/{表}.rs`（加缓存读写） | 适合菜单树/字典/参数这类低频变更数据 |
| **改大屏的统计口径** | `backend/src/repository/screen.rs`（SQL）+ `backend/src/service/screen.rs`（聚合逻辑） | AVG 在 Rust 里算（跨引擎兼容），别改成 SQL 的 `AVG()` |
| **改跨数据源聚合逻辑** | `backend/src/service/screen.rs` 的 `overview` | 用 `if let Some(analytics)` 兜住「没配 analytics」的情况 |
| **开启 WAL** | ⚠️ 需要改架构：`AnyPool` → 具体的 `SqlitePool` + `SqliteConnectOptions` | `Any` 驱动无法通过 URL 设 PRAGMA |
| **排查「为什么没建表」** | 查 `flyway_schema_history`：`sqlite3 backend/data/primary.db "SELECT * FROM flyway_schema_history;"` | 再看启动日志的 `applied=` / `skipped=` |
| **排查「查询慢」** | `EXPLAIN QUERY PLAN`（见第 7.1 节） | 先看走没走索引，再看数据量 |
| **改 Rust 侧的列映射** | `backend/src/repository/{表}.rs` 的 `from_row` | 可空列必须写 `try_get::<Option<T>, _>()` |

---

## 自测题

> 建议先自己写出答案，再展开对照。
> 答案都能在本手册和源码里找到出处。

### 1. 本项目为什么要拆成 `primary` 和 `analytics` 两个数据库？

<details><summary>参考答案</summary>

**三个理由**（见第 1.1 节）：

1. **演示跨数据源读写**：`backend/src/service/screen.rs:117` 的大屏逻辑一次请求里先查 `analytics` 的 `operation_log`，再查 `primary` 的用户数，最后在 Rust 里拼成一份响应；`backend/src/middleware/operation_log.rs:92` 每次请求结束都往 `analytics` 写一行日志。
2. **隔离写入压力**：操作日志是每个请求都写的高频写入，业务操作是低频的。分库后日志写入跟业务写入不抢同一把 SQLite 写锁。
3. **迁移历史独立**：`primary` 的历史表有 V1/V2/V3，`analytics` 只有 V1，互不干扰。

关键约束：**两个库之间不能 JOIN**，所以聚合只能在 Rust 里做。
</details>

### 2. `sys_user` 的 `dept_id` 可能为 NULL，为什么用户列表要用 `LEFT JOIN` 而不是 `INNER JOIN`？

<details><summary>参考答案</summary>

因为 `INNER JOIN` 只保留两边都匹配上的行。`dept_id` 为 NULL 的用户**匹配不到任何部门**，
用 `INNER JOIN` 会让这些用户**整行从列表里消失**——用户数对不上，是很典型的线上事故。

`LEFT JOIN` 保留左表全部行，匹配不上的 `d.dept_name` 为 NULL，
所以 Rust 侧要用 `try_get::<Option<String>, _>("dept_name")` 接收（`backend/src/repository/user.rs:73`）。

见第 2.8 节。
</details>

### 3. 「菜单与权限」的多对多是怎么落地的？说出涉及的三张表和一条完整查询。

<details><summary>参考答案</summary>

**菜单和权限是同一张表 `sys_menu`**，用 `menu_type` 区分：`M`=目录、`C`=菜单、`F`=按钮。
按钮（F）的 `permission` 字段就是权限码。

三张表：`sys_user` → `sys_user_role` → `sys_role` → `sys_role_menu` → `sys_menu`
（关联表是 `sys_user_role` 和 `sys_role_menu`）。

完整查询（`backend/src/repository/user.rs:313`）：

```sql
SELECT DISTINCT m.permission FROM sys_menu m
INNER JOIN sys_role_menu rm ON rm.menu_id = m.id
INNER JOIN sys_user_role ur ON ur.role_id = rm.role_id
WHERE ur.user_id = ? AND m.status = 1 AND m.permission IS NOT NULL AND m.permission <> ''
```

见第 1.5 节。
</details>

### 4. 为什么 `rewrite_placeholders` 改写时必须跳过字符串字面量？如果不跳过会怎样？

<details><summary>参考答案</summary>

因为 SQL 里可能存在 `WHERE remark = 'why?'` 这种**字符串里的问号**。
如果粗暴替换，字符串里的 `?` 会被当成占位符，导致：
- 改写后的参数编号（`$1`、`$2`…）与 `.bind()` 的顺序**错位**；
- 结果是「查出来的数据全错」或「参数个数对不上直接报错」。

而且这种 bug **只在 Postgres 数据源上出现**，SQLite 下永远测不出来。

`rewrite_placeholders` 用状态机跟踪「单引号字符串 / 双引号标识符 / 反引号标识符 / 行注释 / 块注释 / `$$...$$`」六种上下文，
只有不在这些上下文里的 `?` 才被替换。测试见 `backend/src/db/pool.rs:458`。

见第 4.6 节。
</details>

### 5. 迁移脚本 `V1__init_schema.sql` 执行过一次之后，我发现少建了一个索引。正确做法是什么？为什么不能直接改 V1？

<details><summary>参考答案</summary>

**正确做法**：新建 `backend/migrations/sqlite/primary/V{n}__add_index.sql`（n 比现有最大版本号大），
里面写 `CREATE INDEX IF NOT EXISTS ...`，重启服务。日志会显示 `applied=1 skipped=3`。

**为什么不能改 V1**：
1. **checksum 会对不上**。`compute_checksum` 对脚本内容算 SHA-256，
   改动后与 `flyway_schema_history` 里记录的历史 checksum 不同，
   `plan_migrations` 会**直接返回错误**，服务**拒绝启动**
   （`backend/src/db/migrate.rs:313`）。
2. **更本质的原因**：V1 已经在某些数据库上执行过了。
   改它不会让那些数据库自动变成新样子，只会造成「同一个 V 号、两套结构」的环境分叉。

见第 5.4、5.9 节。
</details>

### 6. 迁移脚本的版本号排序，如果按**文件名字符串**排序会出什么问题？

<details><summary>参考答案</summary>

会出「字符串排序 vs 数字排序」的经典 bug：
`V1`、`V10`、`V2`、`V9` 按字符串排序的结果是 `V1, V10, V2, V9`——
**V10 被排到了 V2 前面**，执行顺序完全错误。

本项目的做法是**先解析成 `i64` 再排序**（`backend/src/db/migrate.rs:279`）：

```rust
let version = version_part.parse::<i64>()?;
scripts.sort_by_key(|s| s.version);
```

排序结果 `V1, V2, V9, V10` 才是对的。

见第 5.3 节。
</details>

### 7. 本项目的 `busy_timeout` 是多少？在哪里设的？为什么本项目没开 WAL？

<details><summary>参考答案</summary>

**`busy_timeout = 5000ms`（5 秒）**，是 **SQLx 的 SQLite 驱动默认值**，
不是本项目代码里写的。SQLx 的 `SqliteConnectOptions::default()` 里就是 `Duration::from_secs(5)`。
本项目建连走的是 `AnyPoolOptions::connect(&url)`（`backend/src/db/pool.rs:244`），
走连接 URL 解析的默认路径，所以拿到了驱动默认值。
根目录 README 的「已知限制」里也写了「高并发写入依赖 5s busy_timeout」。

**没开 WAL 的原因**：SQLx 的 SQLite **连接 URL 解析器只认 4 个查询参数**
（`mode` / `cache` / `immutable` / `vfs`），
传 `journal_mode=WAL` 会直接报 `unknown query parameter`。
要设 PRAGMA 必须用 `SqliteConnectOptions` 的链式 API，
但本项目用的是 `AnyPool`——**拿不到具体引擎的选项对象**。
根目录 README 已把这条记为已知限制。

见第 3.4、3.5 节。
</details>

### 8. `UPDATE sys_user SET status = 0;`（没有 WHERE）会发生什么？本项目怎么防？

<details><summary>参考答案</summary>

会**把整张表的用户全部停用**，而且**不报错、不警告**，安静地执行完。

本项目的防线：
1. **代码规约**：所有 `UPDATE` / `DELETE` **无一例外都带 `WHERE id = ?`**。
   可以逐个 repository 文件验证（例如 `backend/src/repository/user.rs:236`、`:259`、`:271`）。
2. **返回值判断**：写操作后用 `result.rows_affected() > 0` 判断有没有命中
   （`backend/src/repository/user.rs:250`），命中 0 条时接口回 404 而不是 200。
3. **事务保护**：像「先删后插」这类多步写操作放在同一个事务里，
   失败会整体回滚，不会留下残缺状态。

见第 2.14 节。
</details>

### 9. 本项目的 `sys_user` 查询里，筛选条件是「关键字 / 状态 / 部门」三选若干。
   为什么用 `(? = '' OR ...)` 这种哨兵值写法，而不是在 Rust 里拼 SQL 字符串？

<details><summary>参考答案</summary>

三个原因：

1. **安全**：拼字符串 = SQL 注入风险。参数绑定让用户输入永远只是「一个值」，不会变成 SQL 结构。
2. **稳定**：SQL 语句的形状**始终只有一种**，数据库可以缓存执行计划；
   动态拼出来的 SQL 每种组合都是一条新语句，计划缓存全部失效。
3. **跨引擎兼容**：条件写法不同的话，哨兵值技巧让一条 SQL 覆盖「筛选 / 不筛选」两种情况，
   在 Rust 里就没有「按引擎分支拼 SQL」的需要。

本项目所有列表查询都是这个套路（`backend/src/repository/user.rs:93`、
`backend/src/repository/role.rs:61`、`backend/src/repository/menu.rs:79` 等）。

另外要注意：像 `ORDER BY` 的列名**不能参数化**，
真要动态排序列必须用**白名单映射**（见第 2.16 节末尾）。

见第 2.2、4.3 节。
</details>

### 10. 为什么大屏的「平均耗时」不写成 SQL 的 `AVG(duration_ms)`，而是在 Rust 里自己算？

<details><summary>参考答案</summary>

因为 **`AVG()` / `SUM()` 的返回类型跨引擎不一致**：
MySQL 的 `SUM` 返回 `DECIMAL`，PostgreSQL 的 `AVG` 返回 `NUMERIC`，
用 SQLx 的 `Any` 驱动读出来时类型映射不统一，容易在 MySQL/PostgreSQL 上报类型错误。

本项目的做法（`backend/src/repository/screen.rs:75` + `backend/src/service/screen.rs:123`）：

```rust
let durations = repository::screen::recent_durations(analytics, AVG_SAMPLE_SIZE).await?;
if !durations.is_empty() {
    let sum: i64 = durations.iter().sum();
    avg_response_ms = sum / durations.len() as i64;
}
```

即：SQL 只负责**取原始值**（`SELECT duration_ms ... LIMIT ?`），
取回一批 `i64` 在 Rust 里求和、求平均——**三种引擎结果完全一致**。

见第 2.4 节。
</details>
