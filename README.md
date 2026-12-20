# MCode 后台管理框架（Vue3 + Element Plus + Rust）

[![CI](https://github.com/ZhSMM/mcode-management/actions/workflows/ci.yml/badge.svg)](https://github.com/ZhSMM/mcode-management/actions/workflows/ci.yml)

> 一个**标准的企业后台管理项目骨架**，用来学习和二次开发。
> 前端 Vue 3 + TypeScript + Element Plus，后端 Rust + Axum + SQLx，
> **菜单和权限全部配置化**——加菜单、改权限不需要改一行路由代码。

---

## 1. 它能做什么

| 能力 | 说明 |
| --- | --- |
| 动态菜单 | 侧边栏由数据库驱动，后台配置即可新增/排序/隐藏 |
| RBAC 权限 | 用户 → 角色 → 菜单/权限点，前后端双端校验（前端隐藏 + 后端 403） |
| 权限指令 | `v-permission` / `v-role`，一行代码控制按钮显隐 |
| 多数据源 | TOML 配置化新增数据源，各自独立连接池与迁移历史 |
| 数据库版本管理 | Flyway 风格：`V{版本号}__{描述}.sql` + checksum 校验 + 历史表 |
| 动态路由 | 后端下发路由树，前端 `import.meta.glob` 自动映射到 `.vue` 页面 |
| 用户/角色/菜单/字典/参数管理 | 完整 CRUD + 角色分配菜单树 |
| 监控大屏 | 1920×1080 自适应大屏：ECharts 五种图表 + 13 种 Element Plus 组件，适合练手 |
| 操作日志 | 写入独立数据源，演示跨库读写 |
| 统一响应与错误处理 | 前后端统一 `{ code, message, data }` |

## 2. 技术栈

**前端**：Vue 3（`<script setup>` + TypeScript）· Vite · Element Plus · Pinia · Vue Router 4 · Axios · ECharts 6
**后端**：Rust 2021 · Axum 0.8 · Tokio · SQLx 0.8（运行时查询）· JWT · Argon2 · Tower-HTTP
**数据库**：SQLite 先行（架构已支持 MySQL / PostgreSQL）

## 3. 快速开始

### 3.1 准备环境

```powershell
# 需要 Rust 1.75+ 与 Node.js 18+
cargo --version
node --version
```

### 3.2 启动后端（终端 1）

```powershell
cd backend
cargo run
```

首次启动会自动：创建 `backend/data/` 目录 → 连接数据源 → **执行数据库迁移** → 建表并写入种子数据 → 监听 `127.0.0.1:3000`。

### 3.3 启动前端（终端 2）

```powershell
cd frontend
npm install
npm run dev
```

浏览器打开 <http://127.0.0.1:5173>。

菜单里有 **监控大屏**（`/screen`）—— 1920×1080 自适应深色大屏，用了 ECharts 的柱状图/折线图/玫瑰图/仪表盘/雷达图，以及 13 种 Element Plus 组件，是练习组件与图表的好素材。

### 3.4 登录

| 账号 | 密码 | 角色 | 能看到什么 |
| --- | --- | --- | --- |
| `admin` | `admin123456` | 超级管理员（`*` 全部权限） | 全部菜单和按钮 |
| `zhangsan` | `zhangsan123456` | 普通运营 | 只有首页 + 用户管理，且用户页只有「查询」「新增」按钮 |
| `lisi` | `lisi123456` | 普通运营（**已停用**） | 无法登录，用来演示「停用用户」 |

> **用 `zhangsan` 登录**是理解权限体系最快的方式：它和 admin 看到的是完全不同的侧边栏。

### 3.5 或者用一键脚本

```powershell
.\scripts\start-backend.ps1    # 终端 1
.\scripts\start-frontend.ps1   # 终端 2
```

## 4. 目录结构

```text
management/
├── CONTRACT.md          # 前后端统一契约（表结构 / API / 权限码），改代码前先看它
├── README.md            # 本文件
├── docs/                # 入门与进阶文档
│   ├── 01-架构总览.md
│   ├── 02-前端入门指南.md
│   ├── 03-后端入门指南.md
│   ├── 04-权限与菜单配置指南.md
│   ├── 05-接口文档.md
│   ├── 06-常见问题排查.md
│   └── 07-想改X该动哪里.md
├── scripts/             # PowerShell 一键启动脚本
├── backend/             # Rust 后端
└── frontend/            # Vue3 前端
```

## 5. 文档导航（**建议按顺序读**）

> **01~09 是「教程」**（按顺序读，从架构到实战）；
> **10~13 是「字典」**（不用按顺序，想查哪个 API 就翻哪个）。

| 文档 | 什么时候读 |
| --- | --- |
| [01 · 架构总览](./docs/01-架构总览.md) | 先搞懂整体结构和一次请求的旅程 |
| [02 · 前端入门指南](./docs/02-前端入门指南.md) | 看懂 Vue3 / Element Plus / Pinia / 路由守卫 / axios 封装 |
| [03 · 后端入门指南](./docs/03-后端入门指南.md) | 看懂 Rust / Axum / SQLx / JWT / 迁移器 |
| [04 · 权限与菜单配置指南](./docs/04-权限与菜单配置指南.md) | **核心**：菜单和权限到底怎么配 |
| [05 · 接口文档](./docs/05-接口文档.md) | 对接接口、查字段含义 |
| [06 · 常见问题排查](./docs/06-常见问题排查.md) | 报错了先查这里 |
| [07 · 想改 X 该动哪里](./docs/07-想改X该动哪里.md) | 动手改代码前的索引 + 自测题 |
| [08 · 监控大屏实战](./docs/08-监控大屏实战.md) | **大屏怎么做的：ECharts 封装、缩放适配、组件练习清单** |
| [09 · CI 配置说明](./docs/09-CI配置说明.md) | **GitHub Actions 怎么配的、怎么本地复现、失败了怎么查** |
| [10 · 前端技术栈速查](./docs/10-前端技术栈速查.md) | **查 API**：Vue3 / TypeScript / Vite / Pinia / Router / Axios 的常用写法 + 本项目真实用法 + 踩坑 |
| [11 · 组件库与大屏速查](./docs/11-组件库与大屏速查.md) | **查组件**：Element Plus 40+ 组件 + ECharts 八种图表模板 + 大屏自适应与生命周期 |
| [12 · 后端技术栈速查](./docs/12-后端技术栈速查.md) | **查 API**：Rust 基础 / Axum 0.8 / Tokio / SQLx / serde / JWT / Argon2 / tracing |
| [13 · SQL 与数据库速查](./docs/13-SQL与数据库速查.md) | **查 SQL**：SQL 基础 / SQLite / 迁移器 / 多数据源 / 性能与安全 |

## 6. 核心设计：菜单和权限为什么不用写代码

```text
sys_menu 表（后台可增删改）
  ├─ M 目录     → 「系统管理」
  ├─ C 菜单     → 「用户管理」component=views/system/user/index
  └─ F 按钮     → 「用户新增」permission=system:user:create

sys_user_role（用户↔角色） + sys_role_menu（角色↔菜单）
```

- 前端显示哪些菜单 → 后端按「用户 → 角色 → 菜单」算好后下发；
- 用户能点哪些按钮 → 关联到该角色的 `F` 类菜单的 `permission`；
- 后端接口 → 用**同一个权限码**再校验一次，权限不足返回 403。

**因此：新增一个菜单 = 建一个 `.vue` 文件 + 后台填一条菜单记录 + 角色勾选。**

详见 [04 · 权限与菜单配置指南](./docs/04-权限与菜单配置指南.md)。

## 7. 多数据源与数据库版本管理

```toml
# backend/config/datasources.toml
default = "primary"

[primary]     # 业务库：用户/角色/菜单/字典/参数/部门
kind = "sqlite"
url = "sqlite://./data/primary.db"
migrations = "sqlite/primary"

[analytics]   # 分析库：操作日志
kind = "sqlite"
url = "sqlite://./data/analytics.db"
migrations = "sqlite/analytics"
```

新增数据源 = 加一段 TOML + 建一个迁移目录，重启生效。
每个数据源有**独立的迁移历史表** `flyway_schema_history`。

改数据库结构的标准流程：

```text
1. 新建 backend/migrations/sqlite/primary/V3__xxx.sql
2. 写增量 SQL
3. 重启后端 → 自动执行并记入历史表
```

> 永远不要修改**已经执行过**的迁移脚本——启动时会做 checksum 校验，不一致会拒绝启动（这正是 Flyway 防止环境漂移的价值）。

## 8. 常用命令

| 位置 | 命令 | 作用 |
| --- | --- | --- |
| `backend/` | `cargo run` | 运行后端 |
| `backend/` | `cargo test` | 跑单元测试 + 集成测试 |
| `backend/` | `cargo fmt` / `cargo clippy` | 格式化 / 静态检查 |
| `backend/` | `cargo build --release` | 打生产包 |
| `frontend/` | `npm run dev` | 开发服务器（热更新） |
| `frontend/` | `npm run type-check` | `vue-tsc` 类型检查 |
| `frontend/` | `npm run build` | 打包到 `dist/` |

## 9. CI 持续集成（GitHub Actions）

仓库自带 [`.github/workflows/ci.yml`](./.github/workflows/ci.yml)，**每次 push 到 `main` 或开 PR 都会自动跑一遍**：

| Job | 步骤 | 对应本地命令 |
| --- | --- | --- |
| 后端 (Rust) | 格式检查 | `cargo fmt --all -- --check` |
| | 静态检查（**warning 也算失败**） | `cargo clippy --all-targets -- -D warnings` |
| | 编译 | `cargo build --locked` |
| | 单元 + 集成测试 | `cargo test --locked` |
| 前端 (Vue3 + TS) | 按锁文件装依赖 | `npm ci` |
| | 类型检查 | `npm run type-check` |
| | 生产构建 | `npx vite build` |

两个 job **互不依赖**，一个挂了另一个照跑，这样一次 push 就能看到全部问题。

> 详见 [09 · CI 配置说明](./docs/09-CI配置说明.md)（workflow 逐段解读、本地复现、常见失败排查、如何扩展）。

## 10. 安全提醒

- `backend/.env` 里的 `JWT_SECRET` **生产环境必须替换**为随机长字符串（改完会让所有已登录用户重新登录，这是预期行为）；
- `.env` 与 `backend/data/`（数据库文件）已在 `.gitignore` 中，**不要提交到仓库**；
- 密码使用 Argon2id 单向哈希存储，任何接口都不会返回 `password_hash`；
- 操作日志写入前会过滤 `password`、`token`、`authorization` 等敏感字段；
- 前端 `v-permission` 只是界面优化，**安全边界在后端的 403 校验**。

## 11. 已验证 / 未验证清单

> 保持诚实：只写真正跑过的。

**已验证**：

- [x] 后端 `cargo build` 通过，**零 warning**；`cargo fmt` 干净
- [x] 后端 `cargo test` 通过：**28 个单元测试 + 13 个集成测试 = 41 项全绿**
- [x] 启动自动执行 Flyway 风格迁移并建表写入种子数据；**二次启动不重复执行**（历史表 `skipped=2`）
- [x] 新增 `V3__add_screen_menu.sql` 增量迁移：自动新增「监控大屏」菜单，已实测 `applied=1 skipped=2`
- [x] 篡改已执行脚本后重启**拒绝启动**并给出明确报错（checksum 校验生效）
- [x] `GET /api/health` 返回 `status:"ok"` 且列出 `primary` / `analytics` 两个数据源
- [x] 登录 `admin/admin123456` 拿到 JWT、`permissions:["*"]`；响应中不含密码哈希
- [x] `GET /api/menus/routes` 返回与契约一致的路由树（首页 / 系统管理 / **监控大屏** / 示例页面）
- [x] 用户增删改查、角色分配菜单、角色分配角色、字典、参数、仪表盘、操作日志（跨数据源）全部可调
- [x] `GET /api/screen/overview` 一次返回整屏数据（真实统计 + 模拟指标），未登录 401
- [x] 无 Token → **401**；Token 无效 → **401**；密码错误 → **401**；账号停用 → **401**；权限不足 → **403**
- [x] 低权限账号（zhangsan）看到的菜单更少、可用权限码更少
- [x] 操作日志写入前过滤敏感字段（密码被替换为 `***`）
- [x] 前端 `npm run type-check`（`vue-tsc --noEmit`）通过，**无 `any` 兜底**
- [x] 前端 `npm run build` 通过（大屏页产物 597KB / gzip 204KB）
- [x] 浏览器实测（无头 Chrome + CDP，脚本见 `scripts/verify-screen.mjs`）：
      登录 → 侧边栏含「监控大屏」→ 进入大屏 → **8 个图表 canvas + 10 个面板 + 6 张指标卡 + 8 条告警 + 6 行日志全部渲染，控制台零错误**
- [x] 登录页高度修复后浏览器实测：渐变背景铺满整个视口，登录卡片垂直居中
- [x] 仓库自带 `scripts/smoke-test.ps1`：13 项接口冒烟全过
- [x] CI 流水线**已在 GitHub Actions 上真实跑绿**（`ubuntu-latest`）：后端 12 步 + 前端 11 步全部 success，零告警；[查看运行记录](https://github.com/ZhSMM/mcode-management/actions/workflows/ci.yml)
- [x] CI 本地等价命令全绿：`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build --locked` / `cargo test --locked` / `npm ci` / `npm run type-check` / `npx vite build`
- [x] `docs/10~13` 四份技术栈速查手册（共 15475 行 / 206 张表格 / 42 道自测题）：**932 条 `文件:行号` 引用经脚本逐条核验，全部指向真实存在的文件与有效行号**；Rust 代码块用 `rustfmt` 解析，70 个完整条目全部通过；SQL 文档里的 10 个 `sys_*` 表名与迁移脚本完全一致

**未验证 / 已知限制**：

- [ ] MySQL / PostgreSQL 引擎下的迁移脚本与业务 SQL **未在真实数据库上跑过**（脚本已按各引擎语法编写并预留目录，本机无实例）
- [ ] **登录后的界面未与真实后端在浏览器里做过完整复核**——前端子任务曾用 mock 后端做过 14 项浏览器检查（菜单渲染、权限按钮显隐、404 跳转等），真实后端的等价复核请自行执行
- [ ] 未实现：JWT 注销黑名单、限流/验证码、Redis 缓存、读写分离、移动端适配、国际化、前端单元测试
- [ ] SQLite 未启用 WAL（SQLx `Any` 驱动无法通过 URL 设 PRAGMA），高并发写入依赖 5s busy_timeout
- [ ] 生产部署（Nginx 反代、TLS、进程守护）未配置

**联调时发现并已修复的 6 个真实缺陷**（可作为「前后端契约怎么对齐」的教材）：

| 缺陷 | 现象 | 根因 | 修复 |
| --- | --- | --- | --- |
| 角色分配菜单失效 | `GET /roles/{id}/menus` 返回 `menu_ids`，前端读 `menuIds` 得到 `undefined`，勾选状态全丢；`PUT` 因字段名不匹配直接 400 | Rust 结构体漏了 `#[serde(rename_all = "camelCase")]` | 补上序列化命名规则 |
| 分配角色失效 | `PUT /users/{id}/roles` 收 `roleIds` 报错 | 同上（`AssignRolesRequest`） | 补上序列化命名规则 |
| 部门下拉无数据 | 前端调 `GET /depts` 得到 404，退化成手填部门 ID | 契约没定义部门接口 | 新增 `/api/depts` 接口（扁平列表 + `system:user:list` 权限） |
| **登录页只有半屏** | 登录页高度塌陷成「卡片高度」，渐变背景只覆盖上半屏；后台布局页同样受影响 | `App.vue` 的 `.app-root` 没有高度 → `height: 100%` 逐级解析到 `auto` 后失效 | `.app-root` 补 `height: 100%`；登录页改用 `min-height: 100vh` |
| **大屏整屏为 0 且图表不显示** | 指标全是 0、只有 2 个 canvas、控制台报 `radarLayout` 异常 | 数据到达前就渲染图表 → 雷达图 `indicator` 为空 → ECharts 内部抛错 → **异常中断了后续所有 mounted 钩子**，连「调接口拉数据」都没执行 | `useECharts` 改为「先 init、后渲染」；雷达图加空数据兜底；每个图表用 `safeRender` 隔离错误 |
| **SQLite 路径跨平台解析不一致** | 本地 Windows 全绿，CI 的 ubuntu 上 `sqlite路径去掉前缀并相对backend目录` 测试失败：`/opt/app/backend/C:/tmp/x.db` | `Path::is_absolute()` 的行为**依赖运行平台**——Windows 认为 `C:/...` 是绝对路径，Linux 认为不是，于是被当成相对路径拼到 backend 目录后面 | 新增跨平台一致的 `is_absolute_path()`：额外识别 Windows 盘符与 Unix 根路径，让同一份 `datasources.toml` 在任何平台上解析结果相同 |

> **教训 1**：Rust 字段用 snake_case、前端用 camelCase 时，**每个 serde 结构体都要写 `#[serde(rename_all = "camelCase")]`**，漏一个就会静默失配。
>
> **教训 2**：CSS 的 `height: 100%` 是相对**父元素**的；链路上任何一环没有确定高度，整条链都会退化成 `auto`。要铺满视口，用 `100vh` 更稳。
>
> **教训 3**：**Vue 的生命周期钩子里抛异常会中断后续钩子**。所以「取数据」和「渲染图表」必须分开隔离，否则一个图表的配置错误会让整页数据都加载不出来。
>
> **教训 4**：**`Path::is_absolute()` 是平台相关函数**。在 Windows 上跑绿的代码，到 Linux 上可能行为不同。
> CI 的价值就在这里——它给你一台**你没在本地用过的操作系统**。

---

## 12. 给初学者的三点建议

1. **先跑起来，再读代码。** 按 3.2 / 3.3 跑通，用 `zhangsan` 登录，对比它和 `admin` 的菜单差异——这是理解权限体系最快的方式。
2. **从一条链路读起。** 打开 `frontend/src/views/system/user/index.vue` 的「查询」按钮，一路读到 `backend/src/repository/user.rs` 的 SQL，你就理解了这套框架的分层。
3. **动手加一个模块。** 照着 [07 章的「商品管理」示例](./docs/07-想改X该动哪里.md) 完整做一遍，比看十遍文档有用。
