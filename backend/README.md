# MCode 管理框架 —— 后端（Rust + Axum 0.8 + SQLx 0.8）

> 本目录是「前后端分离管理系统」的**后端**部分。接口契约以仓库根目录的 `CONTRACT.md` 为唯一事实来源。
> 代码写给初学者看：每个文件顶部都标注了「在架构中的位置 / 初学者先看这里 / 用到的 API」，
> 每个函数都解释了「做什么 + 为什么这样做」。

---

## 1. 5 分钟跑起来（初学者上手步骤）

```powershell
# ① 进入后端目录
cd backend

# ② 准备环境变量（.env 里有真实密钥，不要提交到 Git）
Copy-Item .env.example .env        # Windows PowerShell
# cp .env.example .env             # Linux / macOS

# ③ 编译（第一次会下载依赖，约 1~3 分钟）
cargo build

# ④ 运行（会自动建库 + 执行迁移 + 监听 http://127.0.0.1:3000）
cargo run
```

另开一个终端验证：

```powershell
# 健康检查
curl.exe http://127.0.0.1:3000/api/health

# 登录拿 token
curl.exe -X POST http://127.0.0.1:3000/api/auth/login `
  -H "Content-Type: application/json" `
  -d '{"username":"admin","password":"admin123456"}'
```

跑测试：

```powershell
cargo fmt      # 格式化代码
cargo build    # 编译
cargo test     # 单元测试 + 集成测试
```

---

## 2. 种子账号（数据库里存的是 Argon2id 哈希，不是明文）

| 账号 | 密码 | 昵称 | 角色 | 状态 | 能做什么 |
| --- | --- | --- | --- | --- | --- |
| `admin` | `admin123456` | 超级管理员 | admin | 启用 | 全部权限（`permissions = ["*"]`） |
| `zhangsan` | `zhangsan123456` | 张三 | operator | 启用 | 首页、用户列表、用户新增 |
| `lisi` | `lisi123456` | 李四 | operator | **停用** | 无法登录（用于演示停用校验） |

> 密码哈希写在 `migrations/sqlite/primary/V2__init_data.sql` 里，格式是 PHC 字符串
> `$argon2id$v=19$m=19456,t=2,p=1$<盐>$<哈希>`（argon2 crate 默认参数：Argon2id、19 MiB、t=2、p=1）。
>
> **重新生成密码哈希**（比如要改密码）：
> 在 `backend/` 下新建 `examples/gen_hash.rs`：
>
> ```rust
> fn main() {
>     for (u, p) in [("admin", "admin123456")] {
>         println!("{u}\t{}", management_backend::auth::password::hash_password(p).unwrap());
>     }
> }
> ```
>
> 然后 `cargo run --example gen_hash`，把输出的哈希替换到 `V2__init_data.sql`，
> 再删掉该文件。**注意**：迁移脚本一旦执行过就不能再改（校验和会变），
> 需要改密码请新增 `V3__xxx.sql`，或者直接调用 `PUT /api/users/{id}/password` 接口。

---

## 3. 目录结构

```
backend/
├── Cargo.toml
├── .env.example                  # 环境变量模板（复制成 .env）
├── .gitignore
├── README.md
├── config/datasources.toml       # 多数据源配置（新增数据源只加一段）
├── migrations/                   # Flyway 风格迁移脚本
│   ├── sqlite/primary/V1__init_schema.sql
│   ├── sqlite/primary/V2__init_data.sql
│   ├── sqlite/analytics/V1__init_operation_log.sql
│   ├── mysql/primary/V1__init_schema.sql
│   └── postgres/primary/V1__init_schema.sql
├── src/
│   ├── main.rs                   # 进程入口：读配置 → 建池 → 跑迁移 → 挂路由 → 监听
│   ├── lib.rs                    # 库入口 + bootstrap()（集成测试复用）
│   ├── config.rs                 # .env + datasources.toml 解析
│   ├── error.rs                  # AppError 与 IntoResponse（统一错误格式）
│   ├── response.rs               # 统一响应包装 + 统一入参提取器
│   ├── state.rs                  # AppState（配置 + 数据源注册表）
│   ├── db/
│   │   ├── pool.rs               # DbKind / AnyPool / DataSource / DataSourceRegistry
│   │   └── migrate.rs            # Flyway 风格迁移器（可单测）
│   ├── auth/
│   │   ├── jwt.rs                # JWT 签发/解析
│   │   ├── password.rs           # Argon2id 哈希/校验
│   │   ├── permissions.rs        # 权限码清单（标记类型）
│   │   └── guard.rs              # 提取当前登录人 + 权限校验
│   ├── models/                   # 请求/响应结构体（serde）
│   ├── repository/               # SQL 数据访问层
│   ├── service/                  # 业务逻辑层（含路由树构建）
│   ├── routes/                   # 路由注册与处理器
│   └── middleware/               # CORS、请求日志、操作日志
├── tests/api_test.rs             # 集成测试
└── data/                         # 运行时自动生成的 SQLite 文件（不要提交）
```

---

## 4. 关键设计（初学者重点看这几条）

### 4.1 分层：路由 → 服务 → 数据访问

```
routes/     只做「解析请求 / 组装响应」
service/    只做「业务规则」（校验、组装、跨表查询）
repository/ 只做「SQL」
```

想改业务规则去 `service/`，想优化 SQL 去 `repository/`，想改接口路径去 `routes/`。

### 4.2 只用运行时 SQL 查询

项目**不使用** `sqlx::query!` 宏（它需要在编译期连上数据库，会让 `cargo build` 失败），
统一用 `sqlx::query(...)` + `row.try_get::<i64, _>("id")` 手动映射到自有结构体，
也**不使用** `#[derive(sqlx::FromRow)]`（跨引擎泛型容易编译失败）。

### 4.3 多数据源

`config/datasources.toml` 里每段 `[xxx]` = 一个独立数据源（独立连接池 + 独立迁移目录 + 独立迁移历史）：

```toml
default = "primary"

[primary]
kind = "sqlite"
url = "sqlite://./data/primary.db"
migrations = "sqlite/primary"
run_migrations = true
max_connections = 10

[analytics]
kind = "sqlite"
url = "sqlite://./data/analytics.db"
migrations = "sqlite/analytics"
run_migrations = true
max_connections = 5
```

新增第三个数据源：加一段 `[report]` + 放好 `migrations/sqlite/report/V1__xxx.sql`，重启即生效。
`kind = "sqlite"` 时 `url` 会去掉 `sqlite://` 前缀，剩下的部分按**相对 backend 目录**解析，父目录自动创建。

### 4.4 跨引擎兼容规则

| 场景 | 统一做法 |
| --- | --- |
| 占位符 | 业务 SQL 一律写 `?`，写到 Postgres 数据源时由 `db::pool::rewrite_placeholders` 改成 `$1,$2,...` |
| 布尔 | 一律以 INTEGER `0/1` 存库，Rust/JSON 层用 `bool` |
| 时间 | 一律 TEXT，格式 `YYYY-MM-DD HH:MM:SS` |
| 整数 | MySQL/Postgres 脚本统一用 `BIGINT`，保证 `try_get::<i64>()` 通用 |

### 4.5 Flyway 风格迁移

- 脚本命名：`V{版本号}__{描述}.sql`，按版本号升序执行；
- 每个脚本一个**独立事务**，失败只回滚这一个脚本；
- 执行记录写入 `flyway_schema_history` 表（版本 + SHA-256 校验和 + 执行时间）；
- **已执行脚本的内容不能改**：校验和不一致时服务**启动失败**并明确报错；
- 迁移在**开始监听端口之前**完成，迁移失败则不启动服务。

想看迁移历史：

```powershell
# 用 sqlite3 命令行（若已安装）
sqlite3 data/primary.db "SELECT installed_rank, version, description, checksum, success FROM flyway_schema_history;"
```

### 4.6 认证与权限

- 密码：Argon2id（PHC 字符串），只存哈希；
- 令牌：JWT（HS256），载荷 `sub` / `username` / `iat` / `exp` / `iss=mcode-management`；
- 请求头：`Authorization: Bearer <token>`；
- 权限：服务端**真实校验**。处理器上的 `RequirePerm<PermUserList>` 提取器会查数据库拿当前用户的权限码，
  权限不足返回 **403**，未登录返回 **401**；
- 管理员角色的 `permissions` 是 `["*"]`，后端遇到 `*` 直接放行；
- 操作日志写入 **analytics** 数据源，且会过滤 `password` / `token` / `authorization` 等敏感字段。

---

## 5. 接口速查（前缀 `/api`）

| 方法 | 路径 | 权限 |
| --- | --- | --- |
| GET | `/api/health` | 公开 |
| POST | `/api/auth/login` | 公开 |
| POST | `/api/auth/logout` | 登录 |
| GET | `/api/auth/profile` | 登录 |
| GET | `/api/menus/routes` | 登录（当前用户的动态路由树） |
| GET | `/api/menus` `/api/menus/tree` | `system:menu:list` |
| POST/PUT/DELETE | `/api/menus[/{id}]` | `system:menu:create/update/delete` |
| GET | `/api/users` `/api/users/{id}` | `system:user:list` |
| POST/PUT/DELETE | `/api/users[/{id}]` | `system:user:create/update/delete` |
| PUT | `/api/users/{id}/password` | `system:user:reset-password` |
| PUT | `/api/users/{id}/roles` | `system:user:update` |
| GET/POST/PUT/DELETE | `/api/roles[/{id}]` | `system:role:*` |
| GET/PUT | `/api/roles/{id}/menus` | `system:role:list` / `system:role:assign` |
| GET/POST/PUT/DELETE | `/api/dict-types[/{id}]` | `system:dict:*` |
| GET/POST/PUT/DELETE | `/api/dict-items[/{id}]` | `system:dict:*` |
| GET | `/api/dicts/{dictType}/items` | 登录 |
| GET/POST/PUT/DELETE | `/api/configs[/{id}]` | `system:config:*` |
| GET | `/api/dashboard/summary` | 登录 |
| GET | `/api/operation-logs` | `system:log:list` |

所有响应统一为 `{ "code": 0, "message": "ok", "data": ... }`，HTTP 状态码同时正确（400/401/403/404/500）。

---

## 6. 测试

```powershell
cargo test
```

- **单元测试**（27 个，在 `src/**` 的 `#[cfg(test)]` 模块里）：
  - `db::migrate`：脚本名解析、checksum 计算（忽略 BOM/CRLF 差异）、SQL 切分、
    迁移计划（跳过 / 校验和不一致报错 / 缺失脚本报错）、历史表 DDL 分支；
  - `db::pool`：数据库类型解析、`?` → `$n` 占位符改写（跳过字符串与注释）、SQLite 路径解析；
  - `auth::guard`：权限集合计算（`admin` → `["*"]`）、权限判定；
  - `auth::password`：Argon2id 哈希/校验、随机盐；
  - `auth::jwt`：签发/解析/密钥错误；
  - `service::menu`：路由树构建（目录/菜单/按钮过滤、排序、命名唯一、权限过滤）；
  - `middleware::operation_log`：敏感字段过滤、参数摘要、模块动作推断。
- **集成测试**（12 个，`tests/api_test.rs`）：
  健康检查、登录成功/密码错误/停用账号、动态路由树（管理员与普通用户）、
  401（无 token / 无效 token）、403（权限不足）、用户增删改查全流程、
  迁移幂等（第二次启动不新增历史记录）、操作日志跨数据源写入且密码被过滤。

---

## 7. 已知限制

- `migrations/mysql/**` 与 `migrations/postgres/**` 脚本**未在真实 MySQL / PostgreSQL 服务器上实测**，
  仅按各引擎语法编写；SQLite 路径是实测通过的。
- 后端**未接数据库连接池级别的读写分离/缓存**（Redis），JWT 注销只做「前端清 Token」，
  没有服务端黑名单。
- 操作日志中间件会缓冲请求体（上限 64KB），超出会丢弃内容；本项目暂无文件上传接口。
- 没有接口限流、验证码、审计的二级缓存等生产级增强功能。
