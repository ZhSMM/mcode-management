# 项目契约（CONTRACT.md）

> 本文件是**前后端唯一的事实来源（Single Source of Truth）**。
> 后端（Rust/Axum）与前端（Vue3/Element Plus）都必须严格按本文件实现，任何字段名、接口路径、枚举值都不得自行改名。
>
> 技术选型（已与用户确认）：
> - 前端：**TypeScript** + Vue 3 + Vite + Element Plus + Pinia + Vue Router + Axios
> - 后端：**Rust** + Axum 0.8 + SQLx 0.8（**运行时查询**，不使用 `query!` 宏，避免编译期连库）+ JWT + Argon2
> - 数据库：**SQLite 先行**，但**必须支持多数据源**（配置化新增数据源、独立迁移历史）
> - 数据库脚本版本管理：**Flyway 风格**（版本号脚本 + 校验和 + 历史表），在 Rust 中自行实现迁移器
> - 代码要求：**详细中文注释 + 面向初学者的入门说明**

---

## 1. 仓库目录结构

```
management/
├── CONTRACT.md               # 本文件
├── README.md                 # 总说明（由文档作者编写）
├── docs/                     # 入门与进阶文档（由文档作者编写）
├── scripts/                  # 一键启动脚本（由文档作者编写）
├── backend/                  # Rust 后端
└── frontend/                 # Vue3 前端
```

## 2. 端口与联调

| 服务 | 地址 | 说明 |
| --- | --- | --- |
| Rust 后端 | `http://127.0.0.1:3000` | API 前缀 `/api` |
| Vue 前端 | `http://127.0.0.1:5173` | Vite 开发服务器 |
| 前端代理 | `/api` → `http://127.0.0.1:3000` | 前端 `vite.config.ts` 配置 server.proxy |

前端环境变量：
- `.env.development`：`VITE_API_BASE_URL=/api`（走代理）
- `.env.production`：`VITE_API_BASE_URL=/api`（部署时由 Nginx 反代）

## 3. 后端配置

### 3.1 `backend/.env`（由 `.env.example` 复制，**禁止提交真实密钥**）

```dotenv
APP_HOST=127.0.0.1
APP_PORT=3000
# 允许跨域的前端地址，多个用英文逗号分隔
APP_CORS_ORIGINS=http://localhost:5173,http://127.0.0.1:5173
# 生产环境必须替换为随机长字符串
JWT_SECRET=change-me-to-a-long-random-string
# Token 有效期（秒），默认 7200 = 2 小时
JWT_EXPIRES_IN=7200
# 运行环境：development / production
APP_ENV=development
```

### 3.2 `backend/config/datasources.toml`（多数据源配置，**新增数据源只加一段即可**）

```toml
# 默认数据源名称
default = "primary"

[primary]
kind = "sqlite"                       # sqlite | mysql | postgres
url = "sqlite://./data/primary.db"    # sqlite 时也允许直接写 "./data/primary.db"
migrations = "sqlite/primary"        # 迁移脚本目录（相对 backend/migrations/）
run_migrations = true                 # 启动时是否自动执行迁移
max_connections = 10

[analytics]
kind = "sqlite"
url = "sqlite://./data/analytics.db"
migrations = "sqlite/analytics"
run_migrations = true
max_connections = 5
```

约定：
- `kind=sqlite` 时，后端会把 `sqlite://` 前缀剥掉，把剩余部分当作**相对 backend 目录**的文件路径，并自动创建父目录。
- `kind=mysql` 时 url 形如 `mysql://user:pass@127.0.0.1:3306/dbname`。
- `kind=postgres` 时 url 形如 `postgres://user:pass@127.0.0.1:5432/dbname`。
- `migrations` 目录**不区分数据源与引擎**，即 `backend/migrations/<engine>/<datasource>/V*.sql`；同一 `V` 版本号在多个引擎目录下表示"同一逻辑版本"。

## 4. 数据库表结构

所有表都带注释说明用途。主键统一 `id INTEGER PRIMARY KEY`（SQLite 自增）；迁移到 MySQL/PostgreSQL 时由对应引擎的迁移脚本改写类型（框架已预留 `mysql/`、`postgres/` 脚本目录）。

### 4.1 `sys_dept` 部门表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| parent_id | INTEGER | 父部门 id，0 表示根部门 |
| dept_name | TEXT NOT NULL | 部门名称 |
| dept_code | TEXT | 部门编码 |
| sort_order | INTEGER | 排序号，小的在前 |
| status | INTEGER | 1=启用 0=停用 |
| created_at | TEXT | 创建时间 `YYYY-MM-DD HH:MM:SS` |
| updated_at | TEXT | 更新时间 |

### 4.2 `sys_user` 用户表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| username | TEXT NOT NULL UNIQUE | 登录账号 |
| password_hash | TEXT NOT NULL | Argon2id 哈希（PHC 字符串），**永不返回给前端** |
| nickname | TEXT | 昵称 |
| email | TEXT | 邮箱 |
| phone | TEXT | 手机号 |
| avatar | TEXT | 头像地址 |
| dept_id | INTEGER | 所属部门 id |
| status | INTEGER | 1=启用 0=停用（停用不能登录） |
| remark | TEXT | 备注 |
| last_login_at | TEXT | 最后登录时间 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 4.3 `sys_role` 角色表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| role_code | TEXT NOT NULL UNIQUE | 角色标识，如 `admin` |
| role_name | TEXT NOT NULL | 角色名称 |
| status | INTEGER | 1=启用 0=停用 |
| remark | TEXT | 备注 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 4.4 `sys_user_role` 用户-角色关联表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| user_id | INTEGER | 用户 id |
| role_id | INTEGER | 角色 id |
联合主键 (user_id, role_id)。**任务/业务模块不往用户表塞角色字段，关联关系独立成表。**

### 4.5 `sys_menu` 菜单/权限表（**菜单与权限的唯一来源，可在界面上增删改**）
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| parent_id | INTEGER | 父菜单 id，0 表示顶级 |
| menu_name | TEXT NOT NULL | 菜单名称（目录/菜单/按钮都叫菜单） |
| menu_type | TEXT NOT NULL | `M`=目录 `C`=菜单 `F`=按钮 |
| path | TEXT | 路由地址；目录以 `/` 开头，其子菜单用相对路径；按钮为 NULL |
| component | TEXT | 前端组件路径，如 `views/system/user/index`；目录固定 `Layout`；按钮为 NULL |
| redirect | TEXT | 重定向地址 |
| icon | TEXT | Element Plus 图标组件名，如 `User`、`Setting` |
| permission | TEXT | 权限码，如 `system:user:create`；按钮必填 |
| sort_order | INTEGER | 同级排序号 |
| visible | INTEGER | 1=显示在侧边栏 0=隐藏（路由仍注册） |
| keep_alive | INTEGER | 1=组件缓存 0=不缓存 |
| always_show | INTEGER | 1=只有一个子菜单时也显示父级 0=自动折叠 |
| status | INTEGER | 1=启用 0=停用（停用不返回给前端） |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 4.6 `sys_role_menu` 角色-菜单关联表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| role_id | INTEGER | 角色 id |
| menu_id | INTEGER | 菜单 id |
联合主键 (role_id, menu_id)。**角色能看到的菜单 = 该角色关联的全部 M/C；角色能用的按钮 = 该角色关联的全部 F 的 permission。**

### 4.7 `sys_dict_type` 字典类型表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| dict_name | TEXT NOT NULL | 字典名称，如"用户状态" |
| dict_type | TEXT NOT NULL UNIQUE | 字典类型编码，如 `sys_user_status` |
| status | INTEGER | 1=启用 0=停用 |
| remark | TEXT | 备注 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 4.8 `sys_dict_item` 字典数据表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| dict_type | TEXT NOT NULL | 关联字典类型编码 |
| label | TEXT NOT NULL | 显示文本 |
| value | TEXT NOT NULL | 存储值 |
| sort_order | INTEGER | 排序号 |
| status | INTEGER | 1=启用 0=停用 |
| remark | TEXT | 备注 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 4.9 `sys_config` 参数配置表
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| config_key | TEXT NOT NULL UNIQUE | 参数名 |
| config_value | TEXT | 参数值 |
| config_name | TEXT | 参数显示名 |
| remark | TEXT | 备注 |
| created_at | TEXT | 创建时间 |
| updated_at | TEXT | 更新时间 |

### 4.10 `operation_log` 操作日志表（**放在 analytics 数据源**，用于演示跨数据源读写）
| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | 主键 |
| username | TEXT | 操作人 |
| module | TEXT | 模块，如"用户管理" |
| action | TEXT | 动作，如"新增" |
| method | TEXT | HTTP 方法 |
| path | TEXT | 请求路径 |
| ip | TEXT | 来源 IP |
| params | TEXT | 请求参数摘要（JSON 字符串，**必须过滤 password / token 等敏感字段**） |
| success | INTEGER | 1=成功 0=失败 |
| duration_ms | INTEGER | 耗时毫秒 |
| created_at | TEXT | 发生时间 |

## 5. Flyway 风格迁移规范

- 脚本目录：`backend/migrations/<engine>/<datasource>/`
- 文件名：`V{整数版本号}__{下划线分隔的描述}.sql`，例：`V1__init_schema.sql`、`V2__init_data.sql`
- 历史表名固定为 **`flyway_schema_history`**，字段：
  `installed_rank INTEGER PK, version INTEGER, description TEXT, script TEXT, checksum TEXT, installed_by TEXT, installed_on TEXT, execution_time_ms INTEGER, success INTEGER`
- 执行规则（必须实现）：
  1. 启动时扫描该数据源的脚本目录，按版本号升序排列；
  2. 与历史表比对：**已执行且 checksum 一致 → 跳过；已执行但 checksum 不一致 → 启动失败并明确报错**（Flyway 校验）；
  3. 未执行脚本按版本升序逐个执行，**每个脚本一个事务**，成功后写入历史表；
  4. 版本号必须唯一，重复则启动失败；
  5. 迁移在应用开始监听端口**之前**完成，失败则不启动服务。
- 脚本内容用 SQL 文件直接写，后端不内置建表语句。

## 6. 统一响应格式

```json
{ "code": 0, "message": "ok", "data": ... }
```

- `code = 0` 表示成功；前端 axios 拦截器自动取 `data` 返回给业务代码。
- 分页数据统一结构：

```json
{ "list": [], "total": 0, "page": 1, "pageSize": 10 }
```

- HTTP 状态码同时要正确（400/401/403/404/500），不能一律 200。

### 错误码约定
| code | 含义 |
| --- | --- |
| 0 | 成功 |
| 400 | 参数校验失败 / 业务规则不满足 |
| 401 | 未登录、Token 无效或过期 |
| 403 | 已登录但权限不足 |
| 404 | 资源不存在 |
| 500 | 服务器内部错误 |

### 认证
请求头：`Authorization: Bearer <token>`

JWT 载荷：`sub`（用户 id，字符串）、`username`、`iat`、`exp`、`iss`（固定 `mcode-management`）。
密码使用 **Argon2id** 哈希，格式为 PHC 字符串（`$argon2id$...`），使用 `argon2` crate 的默认参数。

## 7. API 清单

> 所有接口前缀 `/api`。标注"权限"的接口，后端必须做**服务端权限校验**（不能只靠前端隐藏按钮）。

### 7.1 认证 `/api/auth`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| POST | `/auth/login` | 公开 | 登录 |
| POST | `/auth/logout` | 需登录 | 退出（前端清 token 即可，后端返回 ok） |
| GET | `/auth/profile` | 需登录 | 当前用户信息 + 角色 + 权限码 |

**POST /auth/login** 请求体：
```json
{ "username": "admin", "password": "admin123456" }
```
响应 `data`：
```json
{
  "token": "eyJ...",
  "tokenType": "Bearer",
  "expiresIn": 7200,
  "user": { "id": 1, "username": "admin", "nickname": "超级管理员", "avatar": "", "deptId": null, "deptName": null },
  "roles": ["admin"],
  "permissions": ["*"]
}
```
登录失败（账号不存在 / 密码错 / 账号停用）返回 401 或 400 + 中文提示（前端直接展示 `message`）。

**GET /auth/profile** 响应 `data`：`{ "user": {...同上}, "roles": ["admin"], "permissions": ["*"] }`

### 7.2 菜单与路由 `/api/menus`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/menus/routes` | 需登录 | **当前用户可访问的路由树**（前端据此动态生成路由与侧边栏） |
| GET | `/menus` | `system:menu:list` | 菜单列表（扁平，管理页表格用），支持 `?keyword=&status=` |
| GET | `/menus/tree` | `system:menu:list` | 菜单树（含 id，供角色分配勾选） |
| POST | `/menus` | `system:menu:create` | 新增菜单 |
| PUT | `/menus/{id}` | `system:menu:update` | 修改菜单 |
| DELETE | `/menus/{id}` | `system:menu:delete` | 删除菜单（有子节点时拒绝） |

**GET /menus/routes** 响应 `data`（数组）：
```json
[
  {
    "name": "System",
    "path": "/system",
    "component": "Layout",
    "redirect": "/system/user",
    "meta": { "title": "系统管理", "icon": "Setting", "permission": "", "hidden": false, "keepAlive": true, "alwaysShow": true, "order": 2 },
    "children": [
      {
        "name": "SystemUser",
        "path": "user",
        "component": "views/system/user/index",
        "redirect": null,
        "meta": { "title": "用户管理", "icon": "User", "permission": "system:user:list", "hidden": false, "keepAlive": true, "alwaysShow": false, "order": 1 },
        "children": []
      }
    ]
  }
]
```
路由节点字段：`name`（唯一 PascalCase 路由名）、`path`、`component`、`redirect`、`meta`、`children`。
- 目录（M）：`component = "Layout"`，`path` 以 `/` 开头，子节点 `path` 为相对路径（不带前导 `/`）。
- 菜单（C）：`component = "views/xxx/index"`，对应前端 `src/views/xxx/index.vue`。
- 按钮（F）**不出现**在路由树里，但其 `permission` 会出现在用户的 `permissions` 数组里。
- `meta.order` 用菜单的 `sort_order`；同级按 order 升序。

### 7.3 用户 `/api/users`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/users` | `system:user:list` | 分页列表 `?page=1&pageSize=10&keyword=&status=&deptId=` |
| GET | `/users/{id}` | `system:user:list` | 详情 |
| POST | `/users` | `system:user:create` | 新增 |
| PUT | `/users/{id}` | `system:user:update` | 修改（不含密码） |
| PUT | `/users/{id}/password` | `system:user:reset-password` | 重置密码 |
| PUT | `/users/{id}/roles` | `system:user:update` | 分配角色 |
| DELETE | `/users/{id}` | `system:user:delete` | 删除 |

补充约定：
- 重置密码请求体：`PUT /users/{id}/password`，`{ "password": "abc123456" }`（明文，服务端做 Argon2id 哈希后存库）
- 分配角色请求体：`PUT /users/{id}/roles`，`{ "roleIds": [1, 2] }`

### 7.3.1 部门 `/api/depts`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/api/depts` | `system:user:list` | 部门列表（**扁平数组**，前端按 `parentId` 自己拼树） |

响应 `data`：`[{ "id": 1, "parentId": 0, "deptName": "总公司", "deptCode": "HQ", "sortOrder": 1, "status": 1, "createdAt": "..." }]`

> 权限码复用 `system:user:list`，因为部门下拉框只出现在用户表单里。

用户对象：
```json
{ "id": 1, "username": "admin", "nickname": "超级管理员", "email": "", "phone": "",
  "avatar": "", "deptId": 1, "deptName": "研发部", "status": 1, "remark": "",
  "lastLoginAt": null, "createdAt": "2026-01-01 00:00:00",
  "roles": [ { "id": 1, "roleCode": "admin", "roleName": "超级管理员" } ] }
```

### 7.4 角色 `/api/roles`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/roles` | `system:role:list` | 分页 `?page&pageSize&keyword&status` |
| GET | `/roles/{id}/menus` | `system:role:list` | 返回 `{ "menuIds": [1,2,3] }` |
| POST | `/roles` | `system:role:create` | 新增 |
| PUT | `/roles/{id}` | `system:role:update` | 修改 |
| PUT | `/roles/{id}/menus` | `system:role:assign` | 分配菜单/权限 `{ "menuIds": [1,2,3] }` |
| DELETE | `/roles/{id}` | `system:role:delete` | 删除 |

角色对象：
```json
{ "id": 1, "roleCode": "admin", "roleName": "超级管理员", "status": 1, "remark": "拥有全部权限",
  "userCount": 2, "createdAt": "2026-01-01 00:00:00" }
```

### 7.5 字典 `/api/dict-types`、`/api/dict-items`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/dict-types` | `system:dict:list` | 分页 `?page&pageSize&keyword&status` |
| POST/PUT/DELETE | `/dict-types[/{id}]` | `system:dict:create/update/delete` | 增改删 |
| GET | `/dict-items` | `system:dict:list` | 分页 `?page&pageSize&dictType=&keyword` |
| POST/PUT/DELETE | `/dict-items[/{id}]` | `system:dict:create/update/delete` | 增改删 |
| GET | `/dicts/{dictType}/items` | 需登录 | 按类型取启用中的字典项（前端下拉框用） |

字典类型对象：`{ "id": 1, "dictName": "用户状态", "dictType": "sys_user_status", "status": 1, "remark": "", "createdAt": "..." }`
字典项对象：`{ "id": 1, "dictType": "sys_user_status", "label": "正常", "value": "1", "sortOrder": 1, "status": 1, "remark": "" }`

### 7.6 参数配置 `/api/configs`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/configs` | `system:config:list` | 分页 `?page&pageSize&keyword` |
| POST/PUT/DELETE | `/configs[/{id}]` | `system:config:create/update/delete` | 增改删 |

对象：`{ "id": 1, "configKey": "sys.index.logo", "configValue": "logo.png", "configName": "首页Logo", "remark": "" }`

### 7.7 仪表盘 `/api/dashboard`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/dashboard/summary` | 需登录 | 统计卡片数据 |

### 7.7.1 监控大屏 `/api/screen`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/screen/overview` | `dashboard:view` | **一次返回整屏数据**（大屏页面用） |

响应 `data` 结构：

```json
{
  "updatedAt": "2026-01-01 09:00:00",
  "totals": { "onlineUsers": 3, "totalRequests": 127, "errorRate": 15.0,
              "avgResponseMs": 104, "cpuUsage": 84.0, "memoryUsage": 37.0, "uptimeHours": 300 },
  "trend": { "labels": ["10:00"], "visits": [324], "errors": [12] },
  "ranking": { "names": ["用户管理"], "values": [32] },
  "distribution": { "names": ["GET"], "values": [50] },
  "regions": [ { "name": "华东", "value": 362, "rate": 14.9 } ],
  "alerts": [ { "id": 1, "level": "critical", "title": "...", "source": "订单服务", "time": "21:17:16" } ],
  "services": [ { "name": "用户服务", "status": "up", "qps": 170, "responseMs": 304, "uptime": 92.0 } ],
  "logs": [ { "id": 1, "username": "admin", "module": "菜单管理", "action": "查询" } ]
}
```

数据分两类（页面上用标签区分）：
- **真实统计**：`totals` 的请求总数/错误率/平均耗时/在线用户、`ranking`、`distribution`、`logs` —— 全部来自 analytics 数据源的 `operation_log`；
- **模拟指标**：`trend`、`regions`、`alerts`、`services`、CPU/内存 —— 由后端用「确定性伪随机」（时间戳做种子）生成，保证同一分钟内多次请求结果一致。

`alerts[].level` 取值：`critical` / `warning` / `info`；`services[].status` 取值：`up` / `warn` / `down`。
响应 `data`：
```json
{ "userCount": 3, "roleCount": 2, "menuCount": 20, "deptCount": 3,
  "dictCount": 2, "configCount": 3,
  "recentOperationLogs": [ { "id": 1, "username": "admin", "module": "用户管理", "action": "新增", "path": "/api/users", "success": 1, "durationMs": 12, "createdAt": "..." } ] }
```

### 7.8 操作日志 `/api/operation-logs`
| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/operation-logs` | `system:log:list` | 分页 `?page&pageSize&keyword&success`，数据来自 **analytics 数据源** |

### 7.9 健康检查 `/api/health`（公开）
响应 `data`：`{ "status": "ok", "version": "0.1.0", "datasources": [ { "name": "primary", "kind": "sqlite", "ok": true } ] }`

## 8. 权限码清单（必须与种子菜单里的 F 类型按钮一一对应）

| 权限码 | 说明 |
| --- | --- |
| `dashboard:view` | 查看首页 |
| `system:user:list` | 用户列表/详情 |
| `system:user:create` | 新增用户 |
| `system:user:update` | 修改用户 |
| `system:user:delete` | 删除用户 |
| `system:user:reset-password` | 重置密码 |
| `system:role:list` | 角色列表/详情 |
| `system:role:create` | 新增角色 |
| `system:role:update` | 修改角色 |
| `system:role:delete` | 删除角色 |
| `system:role:assign` | 分配菜单权限 |
| `system:menu:list` | 菜单列表/树 |
| `system:menu:create` | 新增菜单 |
| `system:menu:update` | 修改菜单 |
| `system:menu:delete` | 删除菜单 |
| `system:dict:list` | 字典列表 |
| `system:dict:create` | 新增字典 |
| `system:dict:update` | 修改字典 |
| `system:dict:delete` | 删除字典 |
| `system:config:list` | 参数列表 |
| `system:config:create` | 新增参数 |
| `system:config:update` | 修改参数 |
| `system:config:delete` | 删除参数 |
| `system:log:list` | 操作日志列表 |

规则：
- 角色 `admin` 的 `permissions` 返回 `["*"]`，表示拥有全部权限（前端遇到 `*` 视为全通过；后端遇到 `*` 也放行）。
- 其他角色的 `permissions` 是其关联菜单（含按钮）的 `permission` 去重数组。
- 后端校验权限时：用户拥有 `*` → 放行；否则拥有精确权限码 → 放行。

## 9. 菜单种子数据（`V2__init_data.sql` 中固定 id）

| id | parent_id | menu_name | menu_type | path | component | redirect | icon | permission | sort_order | visible | keep_alive | always_show | status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 0 | 首页 | C | /dashboard | views/dashboard/index | — | HomeFilled | dashboard:view | 1 | 1 | 1 | 0 | 1 |
| 2 | 0 | 系统管理 | M | /system | Layout | /system/user | Setting | — | 2 | 1 | 1 | 1 | 1 |
| 3 | 2 | 用户管理 | C | user | views/system/user/index | — | User | system:user:list | 1 | 1 | 1 | 0 | 1 |
| 4 | 2 | 角色管理 | C | role | views/system/role/index | — | Lock | system:role:list | 2 | 1 | 1 | 0 | 1 |
| 5 | 2 | 菜单管理 | C | menu | views/system/menu/index | — | Menu | system:menu:list | 3 | 1 | 1 | 0 | 1 |
| 6 | 2 | 字典管理 | C | dict | views/system/dict/index | — | Dictionary | system:dict:list | 4 | 1 | 1 | 0 | 1 |
| 7 | 2 | 参数配置 | C | config | views/system/config/index | — | Tools | system:config:list | 5 | 1 | 1 | 0 | 1 |
| 8 | 0 | 示例页面 | M | /example | Layout | /example/permission | Document | — | 4 | 1 | 1 | 1 | 1 |
| 9 | 8 | 权限演示 | C | permission | views/example/permission/index | — | View | — | 1 | 1 | 1 | 0 | 1 |

「监控大屏」由 **V3 迁移脚本**新增（不在 V2 里，因为 V2 已经执行过、不能再改）：

| id | parent_id | menu_name | menu_type | path | component | icon | permission | sort_order |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10 | 0 | 监控大屏 | C | /screen | views/screen/index | Monitor | dashboard:view | 3 |

按钮（F）种子：挂在对应 C 菜单下，`parent_id` 指向菜单 id，`path`/`component`/`icon` 均为 NULL。

| id | parent_id | menu_name | menu_type | permission | sort_order | status |
| --- | --- | --- | --- | --- | --- | --- |
| 20 | 3 | 用户查询 | F | system:user:list | 1 | 1 |
| 21 | 3 | 用户新增 | F | system:user:create | 2 | 1 |
| 22 | 3 | 用户修改 | F | system:user:update | 3 | 1 |
| 23 | 3 | 用户删除 | F | system:user:delete | 4 | 1 |
| 24 | 3 | 重置密码 | F | system:user:reset-password | 5 | 1 |
| 30 | 4 | 角色查询 | F | system:role:list | 1 | 1 |
| 31 | 4 | 角色新增 | F | system:role:create | 2 | 1 |
| 32 | 4 | 角色修改 | F | system:role:update | 3 | 1 |
| 33 | 4 | 角色删除 | F | system:role:delete | 4 | 1 |
| 34 | 4 | 分配权限 | F | system:role:assign | 5 | 1 |
| 40 | 5 | 菜单查询 | F | system:menu:list | 1 | 1 |
| 41 | 5 | 菜单新增 | F | system:menu:create | 2 | 1 |
| 42 | 5 | 菜单修改 | F | system:menu:update | 3 | 1 |
| 43 | 5 | 菜单删除 | F | system:menu:delete | 4 | 1 |
| 50 | 6 | 字典查询 | F | system:dict:list | 1 | 1 |
| 51 | 6 | 字典新增 | F | system:dict:create | 2 | 1 |
| 52 | 6 | 字典修改 | F | system:dict:update | 3 | 1 |
| 53 | 6 | 字典删除 | F | system:dict:delete | 4 | 1 |
| 60 | 7 | 参数查询 | F | system:config:list | 1 | 1 |
| 61 | 7 | 参数新增 | F | system:config:create | 2 | 1 |
| 62 | 7 | 参数修改 | F | system:config:update | 3 | 1 |
| 63 | 7 | 参数删除 | F | system:config:delete | 4 | 1 |
| 70 | 1 | 操作日志 | F | system:log:list | 1 | 1 |

> 按钮 70 挂在"首页"下，用于演示"首页"也可以有按钮级权限；实际菜单里再补一条日志菜单不必要。

角色种子：
| id | role_code | role_name | status | remark |
| --- | --- | --- | --- | --- |
| 1 | admin | 超级管理员 | 1 | 拥有系统全部权限（`*`） |
| 2 | operator | 普通运营 | 1 | 仅可查看首页与用户列表 |

- 角色 1 关联**全部**菜单 id（含按钮），并且后端对 `admin` 角色额外返回 `*`。
- 角色 2 关联菜单 id `1, 2, 3, 20, 21`（首页 + 用户管理 + 用户查询/新增按钮）。

用户种子：
| id | username | password | nickname | dept_id | status |
| --- | --- | --- | --- | --- | --- |
| 1 | admin | `admin123456` | 超级管理员 | 1 | 1 |
| 2 | zhangsan | `zhangsan123456` | 张三 | 2 | 1 |
| 3 | lisi | `lisi123456` | 李四 | 2 | 0 |

- 用户 1 关联角色 1；用户 2、3 关联角色 2。
- 密码哈希在 `V2__init_data.sql` 里**不能写死明文哈希**时，允许后端在首次启动时按 `username:password` 规则补种；更简单的做法：迁移脚本写入固定 Argon2id 哈希字符串（后端用 Argon2id 默认参数生成，生成命令在 README 说明）。

部门种子：
| id | parent_id | dept_name | dept_code | sort_order | status |
| --- | --- | --- | --- | --- | --- |
| 1 | 0 | 总公司 | HQ | 1 | 1 |
| 2 | 1 | 研发部 | RD | 1 | 1 |
| 3 | 1 | 测试部 | QA | 2 | 1 |

字典种子：
- 字典类型 `sys_user_status`（用户状态）：1=正常，0=停用
- 字典类型 `sys_common_status`（通用状态）：1=启用，0=禁用

参数配置种子：
| config_key | config_value | config_name |
| --- | --- | --- |
| `sys.index.title` | `MCode 管理框架` | 首页标题 |
| `sys.upload.maxSize` | `10` | 上传大小限制(MB) |
| `sys.user.defaultPassword` | `12345678` | 新建用户默认密码 |

## 10. 后端 Rust 工程结构与约束

```
backend/
├── Cargo.toml
├── .env.example
├── .gitignore
├── README.md
├── config/datasources.toml
├── migrations/
│   ├── sqlite/primary/V1__init_schema.sql
│   ├── sqlite/primary/V2__init_data.sql
│   ├── sqlite/analytics/V1__init_operation_log.sql
│   ├── mysql/primary/V1__init_schema.sql
│   └── postgres/primary/V1__init_schema.sql
├── src/
│   ├── main.rs          # 入口：读配置 → 建池 → 跑迁移 → 挂路由 → 监听
│   ├── config.rs        # .env + datasources.toml 解析
│   ├── error.rs         # AppError 与 IntoResponse
│   ├── response.rs      # 统一响应包装
│   ├── state.rs         # AppState（配置 + 数据源注册表）
│   ├── db/
│   │   ├── mod.rs
│   │   ├── pool.rs      # DbKind / AnyPool / DataSource / DataSourceRegistry
│   │   └── migrate.rs   # Flyway 风格迁移器（可单测）
│   ├── auth/
│   │   ├── mod.rs
│   │   ├── jwt.rs       # 签发/解析
│   │   ├── password.rs  # Argon2id 哈希/校验
│   │   └── guard.rs     # 提取当前登录人 + 权限校验
│   ├── models/          # 请求/响应结构体（serde）
│   ├── repository/      # SQL 数据访问层
│   ├── service/         # 业务逻辑层
│   ├── routes/          # 路由注册与处理器
│   └── middleware/      # CORS、请求日志、操作日志
└── tests/
    └── api_test.rs      # 集成测试：登录 → 动态菜单 → CRUD
```

硬性约束：
- **SQLx 只用运行时查询**（`sqlx::query` / `query_as`），禁止 `sqlx::query!` 宏（需要编译期数据库）。
- Rust edition 2021。
- 依赖版本建议：`axum 0.8`、`tokio 1`、`sqlx 0.8`（features: runtime-tokio, tls-rustls, sqlite, mysql, postgres, chrono, macros）、`jsonwebtoken 9`、`argon2 0.5`、`tower-http 0.6`（cors, trace）、`serde 1`、`serde_json 1`、`dotenvy 0.15`、`tracing 0.1`、`tracing-subscriber 0.3`、`sha2 0.10`、`toml 0.8`、`thiserror 2`、`chrono 0.4`。
- **跨引擎兼容**：业务 SQL 用 `?` 占位符（Postgres 由后端改写为 `$1,$2,...`）；布尔统一用 INTEGER 0/1 存储，Rust 层转 `bool`；时间统一存 TEXT（`YYYY-MM-DD HH:MM:SS`）。
- 每个模块文件顶部写「在架构中的位置 / 用到的 API / 初学者先看这里」，函数注释说明「做什么 + 为什么」。
- 关键逻辑必须有单元测试（至少：迁移器版本比较与校验和、权限集合计算、路由树构建）。

## 11. 前端 Vue 工程结构与约束

```
frontend/
├── package.json
├── vite.config.ts
├── tsconfig.json
├── tsconfig.node.json
├── index.html
├── .env.development
├── .env.production
├── README.md
└── src/
    ├── main.ts
    ├── App.vue
    ├── api/
    │   ├── request.ts      # axios 实例 + 拦截器（统一解包 code/data、401 跳登录）
    │   ├── auth.ts
    │   ├── menu.ts
    │   ├── user.ts
    │   ├── role.ts
    │   ├── dict.ts
    │   ├── config.ts
    │   ├── dashboard.ts
    │   └── operationLog.ts
    ├── types/api.ts        # 与后端结构体一一对应的 TS interface
    ├── router/index.ts     # 静态路由（登录/404）+ 动态路由注入
    ├── router/guard.ts     # 全局前置守卫
    ├── store/index.ts
    ├── store/modules/user.ts       # token / profile / roles / permissions
    ├── store/modules/permission.ts # 动态路由表 + 菜单树
    ├── store/modules/app.ts        # 侧边栏折叠、主题
    ├── layout/index.vue
    ├── layout/components/Sidebar.vue
    ├── layout/components/SidebarItem.vue
    ├── layout/components/Navbar.vue
    ├── layout/components/Breadcrumb.vue
    ├── layout/components/AppMain.vue
    ├── directives/permission.ts   # v-permission / v-role
    ├── components/PageContainer.vue
    ├── components/DictTag.vue
    ├── styles/index.css
    ├── styles/variables.css
    └── views/
        ├── login/index.vue
        ├── dashboard/index.vue
        ├── system/user/index.vue
        ├── system/role/index.vue
        ├── system/menu/index.vue
        ├── system/dict/index.vue
        ├── system/config/index.vue
        ├── example/permission/index.vue
        ├── profile/index.vue
        └── error/404.vue
```

硬性约束：
- Vue 3 **组合式 API + `<script setup lang="ts">`**。
- Element Plus **全量引入**（`app.use(ElementPlus)`），图标全量注册后可用字符串名渲染（后端 `meta.icon` 就是 Element Plus 图标名）。
- Pinia 使用 store 模块写法。
- **动态路由**：用 `import.meta.glob('../views/**/*.vue')` 建立 `组件路径 → 组件` 映射，`component` 字段 `views/system/user/index` 对应 key `../views/system/user/index.vue`。
- 路由守卫流程：
  1. 未登录且非白名单路由 → 重定向 `/login?redirect=<原路径>`；
  2. 已登录但角色/菜单未加载 → 调 `/auth/profile` 与 `/menus/routes`，生成路由并 `router.addRoute`；
  3. 已加载 → `next()`；无权限路径 → 跳转 `/404`。
- `v-permission="'system:user:create'"`：无权限则移除该元素；`permissions` 含 `*` 一律保留。
- `v-role="'admin'"`：同上，基于角色码。
- axios 响应拦截：HTTP 2xx 且 `code === 0` → 返回 `data`；否则 `ElMessage.error(message)` 并 reject；401 → 清 token 并跳登录页。
- 请求拦截：注入 `Authorization: Bearer <token>`。
- 所有页面要写「本页做什么 / 关键字段说明 / 想改哪里」的顶部注释。
- `npm run build` 与 `npm run type-check`（vue-tsc）必须通过。

## 12. 验收标准

后端：
1. `cargo build` 通过（无 warning 级别的错误）；
2. `cargo test` 通过（迁移器、权限、路由树、集成测试）；
3. `cargo run` 后 `GET /api/health` 返回 `status: "ok"` 且列出两个数据源；
4. `POST /api/auth/login` 用 admin/admin123456 返回 token；
5. 带 token 调 `GET /api/menus/routes` 返回按契约的路由树；
6. 不带 token 访问受保护接口返回 401；带 token 但权限不足返回 403；
7. 再次启动不会重复执行迁移（历史表不重复插入），篡改已执行脚本后启动报错。

前端：
1. `npm install && npm run type-check && npm run build` 通过；
2. 登录页可用 admin/admin123456 登录，登录后侧边栏按后端菜单动态渲染；
3. 用户/角色/菜单/字典/参数页面可完成增删改查；
4. 角色页可分配菜单（勾选树），重新登录后菜单随之变化；
5. 菜单页新增菜单后重新登录出现新菜单；
6. 无权限的按钮不显示。

联调：
1. 前端 `/api` 代理到后端成功；
2. 后端 `config/datasources.toml` 增加第三个数据源后重启即可生效，且各自维护独立迁移历史；
3. 操作日志写入 analytics 数据源。
