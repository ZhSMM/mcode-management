# 管理框架前端（frontend）

Vue 3 + TypeScript + Vite + Element Plus + Pinia + Vue Router + Axios 实现的后台管理前端。

接口与字段全部遵循根目录 [`CONTRACT.md`](../CONTRACT.md)，前端是**唯一的前端事实来源**。

---

## 1. 快速开始

```bash
cd frontend
npm install          # 安装依赖
npm run dev          # 启动开发服务器 → http://localhost:5173
```

| 命令 | 作用 |
| --- | --- |
| `npm run dev` | 启动开发服务器（端口 5173，`/api` 自动代理到 `http://127.0.0.1:3000`） |
| `npm run build` | 类型检查 + 生产构建，产物在 `dist/` |
| `npm run preview` | 本地预览 `dist/` 产物（**注意：没有代理**，接口会 404） |
| `npm run type-check` | 只做类型检查（`vue-tsc --noEmit`），不打包 |
| `npm run type-check:node` | 单独检查 `vite.config.ts` |

> 第一次跑起来前请先启动后端（`backend/`），否则登录接口会报"网络异常"。

默认测试账号（见 CONTRACT 第 9 节种子数据）：

- `admin` / `admin123456` —— 超级管理员，权限码为 `*`
- `zhangsan` / `zhangsan123456` —— 普通运营，只能看首页与用户列表

---

## 2. 目录结构

```
frontend/
├── index.html                 # HTML 入口，Vite 从这里开始
├── vite.config.ts             # 构建配置：别名 @、端口 5173、/api 代理
├── tsconfig.json              # TypeScript 配置（strict 严格模式）
├── tsconfig.node.json         # vite.config.ts 的独立 TS 配置
├── .env.development           # 开发环境变量
├── .env.production            # 生产环境变量
└── src/
    ├── main.ts                # 应用入口：装配 pinia / router / Element Plus / 指令 / 图标
    ├── App.vue                # 根组件，只渲染 <router-view />
    ├── api/                   # ★ 所有 HTTP 调用都在这里
    │   ├── request.ts         #   axios 实例 + 拦截器（拆包、401 跳转）
    │   ├── auth.ts            #   登录 / 退出 / 当前用户
    │   ├── menu.ts            #   菜单与路由树
    │   ├── user.ts            #   用户 CRUD
    │   ├── role.ts            #   角色 CRUD + 分配菜单
    │   ├── dict.ts            #   字典类型 / 字典数据
    │   ├── config.ts          #   参数配置
    │   ├── dashboard.ts       #   首页统计
    │   ├── operationLog.ts    #   操作日志
    │   ├── screen.ts          #   监控大屏（一次接口拿整屏数据）
    │   └── dept.ts            #   部门下拉（契约未定义接口，做了降级处理，见下文）
    ├── types/
    │   ├── api.ts             # ★ 与后端一一对应的 TS interface
    │   └── router.d.ts        # 扩展 route.meta 的类型
    ├── router/
    │   ├── index.ts           # 静态路由（登录 / 404 / 个人中心）
    │   └── guard.ts           # ★ 全局前置守卫：登录校验 + 动态路由加载
    ├── store/                 # Pinia 状态仓库
    │   ├── index.ts           #   pinia 实例
    │   └── modules/
    │       ├── user.ts        #   token / 用户 / 角色 / 权限码
    │       ├── permission.ts  #   ★ 动态路由生成（后端路由树 → Vue Router 路由）
    │       └── app.ts         #   侧边栏折叠、主题
    ├── utils/
    │   ├── token.ts           #   token 存取（localStorage）
    │   ├── icon.ts            #   图标名 → 组件
    │   └── echarts.ts         # ★ ECharts 按需注册 + useECharts 组合式函数
    ├── directives/
    │   └── permission.ts      # ★ v-permission / v-role 自定义指令
    ├── layout/                # 后台整体框架
    │   ├── index.vue          #   布局容器
    │   └── components/        #   Sidebar / SidebarItem / Navbar / Breadcrumb / AppMain
    ├── components/            # 通用组件
    │   ├── PageContainer.vue  #   页面容器（标题 + 操作区 + 内容区）
    │   └── DictTag.vue        #   状态标签（0/1 → 禁用/启用）
    ├── styles/                # 全局样式与 CSS 变量
    └── views/                 # ★ 业务页面（与后端 sys_menu.component 一一对应）
        ├── login/index.vue
        ├── dashboard/index.vue
        ├── screen/index.vue   #   ★ 监控大屏（ECharts + 13 种 Element Plus 组件）
        ├── system/{user,role,menu,dict,config}/index.vue
        ├── example/permission/index.vue
        ├── profile/index.vue
        └── error/404.vue
```

---

## 3. 环境变量

| 变量 | 开发 | 生产 | 说明 |
| --- | --- | --- | --- |
| `VITE_API_BASE_URL` | `/api` | `/api` | axios 的 `baseURL` |

- 开发时 `/api` 由 Vite 代理转发到 `http://127.0.0.1:3000`（见 `vite.config.ts` 的 `server.proxy`）；
- 生产时 `/api` 由 Nginx 反向代理，前端产物里不含任何后端地址；
- 只有以 `VITE_` 开头的变量才会注入到浏览器代码里，**不要**把密钥写进 `.env`。

---

## 4. 四个核心机制（初学者重点）

### 4.1 axios 统一封装 —— `src/api/request.ts`

```
请求拦截器：自动加 Authorization: Bearer <token>
响应拦截器：body.code === 0  →  直接返回 body.data（业务代码拿到的就是数据本身）
            否则              →  ElMessage.error(message) 并 reject
            HTTP 401         →  清 token + 跳 /login?redirect=<原路径>
```

业务代码里不用再写 `if (res.code === 0)`：

```ts
const data = await getUsers({ page: 1, pageSize: 10 })   // data 就是 PageResult<SysUser>
```

### 4.2 动态路由 —— `src/store/modules/permission.ts`

```
后端 sys_menu 表
   │ GET /api/menus/routes（后端只返回当前用户有权限的 M/C 菜单）
   ▼
backendRoutes（原始路由树）
   │ toRouteRecord()：转成 Vue Router 的 RouteRecordRaw
   │ resolveComponent()：把 component 字符串映射成真正的 Vue 组件
   ▼
generatedRoutes ──► router.addRoute()（在 router/guard.ts 里执行）
```

组件映射靠 Vite 的 `import.meta.glob`：

```ts
const viewModules = import.meta.glob<Component>('../../views/**/*.vue')
```

- 本文件在 `src/store/modules/` 下，所以路径是 `../../views`；
- glob 的键是相对路径（`../../views/system/user/index.vue`），
  代码里统一去掉 `../` 前缀存成 `views/system/user/index.vue`，
  正好对应后端 `sys_menu.component` 的写法；
- 后端 `component = "Layout"` 的目录节点，映射到 `src/layout/index.vue`；
- 后端 `component = "views/system/user/index"` 的菜单节点，映射到 `src/views/system/user/index.vue`。

### 4.3 路由守卫 —— `src/router/guard.ts`

```
① 没有 token？          → 白名单放行，否则跳 /login?redirect=<原路径>
② 已登录还访问 /login？  → 回首页
③ 用户资料没加载？       → GET /api/auth/profile 拿角色与权限码
④ 动态路由没注册？       → GET /api/menus/routes → addRoute → 重新导航一次
⑤ 都就绪                → next()
```

> 第 ④ 步最后那句"重新导航一次"很关键：第一次跳转时动态路由还不存在，
> 路由匹配不到目标地址，必须用 `next({ path, query, hash, replace: true })` 再走一遍。

### 4.4 权限指令 —— `src/directives/permission.ts`

```vue
<el-button v-permission="'system:user:create'">新增</el-button>   <!-- 按权限码 -->
<el-button v-role="'admin'">只有超管可见</el-button>                <!-- 按角色码 -->
```

判定规则：权限集合里有 `*` 一律放行；否则必须精确包含该权限码。
没有权限的元素会**从 DOM 里移除**（不是简单隐藏），避免被 Tab 键聚焦。

> ⚠️ 前端隐藏按钮只是体验优化，**后端必须自己校验权限**，否则绕过界面直接调接口就能越权。

---

## 5. 常见报错

| 现象 | 原因 | 解决 |
| --- | --- | --- |
| 登录报"网络异常，请检查后端服务是否启动" | 后端没启动或端口不对 | 先跑 `backend/`，确认 `http://127.0.0.1:3000/api/health` 能通 |
| 登录报 401 | 账号密码错，或账号被停用 | 种子账号是 `admin / admin123456`；停用账号不能登录 |
| 登录后侧边栏是空的 | 该账号没有任何菜单权限 | 用 admin 登录，在「角色管理 → 分配权限」里勾菜单 |
| 菜单加了但不显示 | 改完菜单需要重新登录 | 菜单数据在登录时缓存在 Pinia 里，重新登录即可 |
| 页面显示 404 | 访问了没有权限的路径，或菜单 `component` 路径写错 | 检查 `sys_menu.component` 是否与 `src/views` 下的文件一致（前端会在控制台打印"组件不存在"警告） |
| `TS2322` 之类的类型报错 | 字段名与契约不一致 | 以 `CONTRACT.md` 和 `src/types/api.ts` 为准，**不要用 `any` 糊** |
| `vue-tsc` 报某个 `.vue` 文件错 | 模板里用了未定义的变量 | 检查 `<script setup>` 里是否 `import` / 定义了它 |
| 端口 5173 被占用 | 上一个 dev server 没关 | `strictPort: true` 会直接报错，换端口请改 `vite.config.ts` |
| npm 报 `esbuild` 安装脚本被跳过 | npm 11 默认拦截依赖的 postinstall | 执行 `node node_modules/esbuild/install.js`，或 `npm approve-scripts esbuild` |

---

## 6. 新增一个业务页面（5 步）

假设要新增「系统管理 / 部门管理」，页面文件放 `src/views/system/dept/index.vue`。

**第 1 步：写页面组件**

在 `src/views/system/dept/index.vue` 里写 `<script setup lang="ts">`，
文件顶部写「在架构中的位置 / 初学者先看这里 / 用到的 API」三段注释。
接口写在 `src/api/dept.ts`（不要在组件里直接用 axios）。

**第 2 步：加接口方法**

在 `src/api/` 下对应的文件里加函数，返回类型用 `src/types/api.ts` 里的 interface：

```ts
export function getDepts(params: DeptListQuery): Promise<PageResult<SysDept>> {
  return request.get<PageResult<SysDept>>('/depts', { params })
}
```

**第 3 步：加类型**

在 `src/types/api.ts` 里加 `SysDept`、`DeptListQuery` 等 interface，字段名必须与后端一致。

**第 4 步：在后台加菜单（重要）**

路由是**后端下发**的，前端不写死！所以要去「菜单管理」页新增一条菜单：

| 字段 | 填什么 |
| --- | --- |
| 菜单类型 | `C`（菜单） |
| 路由地址 | `dept`（相对父目录的路径） |
| 组件路径 | `views/system/dept/index`（**对应第 1 步的文件路径，不带 .vue**） |
| 权限码 | `system:dept:list` |
| 图标 | Element Plus 图标名，如 `OfficeBuilding` |
| 上级菜单 | 挂在「系统管理」下面 |

新增完**重新登录**，侧边栏就会出现这个菜单，路由也会自动注册。

**第 5 步：加按钮权限（可选）**

在「菜单管理」里再新增 `F`（按钮）类型菜单，父菜单选刚才那条 `C` 菜单，
权限码填 `system:dept:create` 之类；然后在页面里写：

```vue
<el-button v-permission="'system:dept:create'">新增</el-button>
```

最后在「角色管理 → 分配权限」里给对应角色勾上这个按钮。

---

## 7. 契约未覆盖的部分（已知限制）

| 项 | 说明 |
| --- | --- |
| 部门接口 | CONTRACT 第 7 节没有定义部门接口，但 `sys_user.dept_id` 需要选部门。`src/api/dept.ts` 会尝试 `GET /api/depts`，取不到时用户表单会自动降级为"直接输入部门 ID"的数字框，不影响页面其它功能 |
| 个人中心 | 契约里 `GET /auth/profile` 返回的用户对象不含邮箱/手机，所以个人中心页会再用 `GET /users/{id}` 查一次详情（需要 `system:user:list` 权限） |
| 新增用户的角色 | 契约没有明确 `POST /users` 是否接收 `roleIds`。前端在请求体里带上 `roleIds`，若后端忽略该字段，可用「分配角色」按钮（`PUT /users/{id}/roles`）补设 |
| 菜单接口字段名 | 契约未给出 `GET /api/menus` 的 JSON 结构，前端按全局惯例使用 camelCase（`parentId`、`menuName`、`sortOrder`…）。若后端返回 snake_case，需要在 `src/api/menu.ts` 里做一次字段映射 |

---

## 8. 自测清单

```bash
npm install --no-audit --no-fund
npm run type-check     # 必须无输出（无报错）
npm run build          # 必须出现 "✓ built in xxx s"
```

手工验证：

1. `admin / admin123456` 登录 → 侧边栏出现「首页 / 系统管理 / 示例页面」；
2. 「系统管理 → 用户管理」能新增、编辑、删除用户；
3. 「角色管理 → 分配权限」勾选菜单 → 退出用 `zhangsan` 登录 → 侧边栏只剩首页和用户管理；
4. 「菜单管理」新增一条菜单 → 重新登录后侧边栏出现；
5. 「示例页面 → 权限演示」对比 admin 与 zhangsan 的按钮差异；
6. 直接在地址栏敲 `/system/user`（未登录）→ 跳到登录页且带上 `?redirect=`。
