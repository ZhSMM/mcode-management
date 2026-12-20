/**
 * 在架构中的位置：前端与后端之间的「数据契约层」。
 *   这里的每一个 interface 都对应 CONTRACT 第 6/7/8 节里后端返回或接收的 JSON 结构，
 *   字段名必须与契约**一字不差**，否则接口就"对不上字段"了。
 *
 * 初学者先看这里：
 *   - `ApiResult<T>`：后端统一响应格式 `{ code, message, data }`；
 *     axios 拦截器会把 `code === 0` 的响应拆包，业务代码直接拿到 `data`（所以业务代码里
 *     看到的就是 `UserItem[]`、`PageResult<T>` 这些"裸"类型）。
 *   - `PageResult<T>`：分页数据统一结构 `{ list, total, page, pageSize }`。
 *   - `xxxRequest`：POST/PUT 请求体；`xxxQuery`：GET 查询参数。
 *
 * 用到的 API / 关键概念：
 *   - TypeScript 的 `interface`：描述对象"长什么样"的编译期契约；
 *   - `| null`：后端可能返回 null（数据库字段可空），必须显式写出来，不能用 any 蒙混过关。
 */

/* ------------------------------------------------------------------ */
/* 6. 统一响应格式                                                      */
/* ------------------------------------------------------------------ */

/** 后端统一响应包装：code = 0 表示成功 */
export interface ApiResult<T> {
  code: number
  message: string
  data: T
}

/** 分页数据的统一结构（CONTRACT 第 6 节） */
export interface PageResult<T> {
  list: T[]
  total: number
  page: number
  pageSize: number
}

/* ------------------------------------------------------------------ */
/* 7.1 认证                                                             */
/* ------------------------------------------------------------------ */

/** 登录请求体 */
export interface LoginRequest {
  username: string
  password: string
}

/** 当前登录用户的简要信息 */
export interface CurrentUser {
  id: number
  username: string
  nickname: string
  avatar: string
  deptId: number | null
  deptName: string | null
}

/** 登录成功后的返回体（CONTRACT 7.1） */
export interface LoginResult {
  token: string
  tokenType: string
  expiresIn: number
  user: CurrentUser
  roles: string[]
  permissions: string[]
}

/** GET /auth/profile 的返回体 */
export interface ProfileResult {
  user: CurrentUser
  roles: string[]
  permissions: string[]
}

/* ------------------------------------------------------------------ */
/* 7.2 菜单与路由                                                       */
/* ------------------------------------------------------------------ */

/** 路由节点的 meta（前端用它渲染标题、图标、面包屑、缓存策略） */
export interface RouteMeta {
  /** 菜单标题（侧边栏与面包屑显示的文字） */
  title: string
  /** Element Plus 图标组件名，如 "User"、"Setting"；后端只存字符串 */
  icon: string
  /** 访问该页面需要的权限码 */
  permission: string
  /** 是否在侧边栏隐藏（路由仍然注册） */
  hidden: boolean
  /** 是否缓存组件（keep-alive） */
  keepAlive: boolean
  /** 只有一个子菜单时是否仍显示父级 */
  alwaysShow: boolean
  /** 同级排序号，越小越靠前 */
  order: number
}

/** 后端返回的路由树节点（GET /menus/routes） */
export interface BackendRoute {
  /** 唯一路由名（PascalCase） */
  name: string
  /** 目录以 / 开头，子菜单用相对路径 */
  path: string
  /** "Layout" 或 "views/xxx/index"；按钮（F）不会出现在路由树里 */
  component: string
  redirect: string | null
  meta: RouteMeta
  children: BackendRoute[]
}

/** 菜单类型：M=目录 C=菜单 F=按钮 */
export type MenuType = 'M' | 'C' | 'F'

/** 菜单对象（管理页表格用） */
export interface SysMenu {
  id: number
  parentId: number
  menuName: string
  menuType: MenuType
  path: string | null
  component: string | null
  redirect: string | null
  icon: string | null
  permission: string | null
  sortOrder: number
  /** 1=侧边栏显示 0=隐藏 */
  visible: number
  /** 1=缓存 0=不缓存 */
  keepAlive: number
  /** 1=总是显示父级 0=自动折叠 */
  alwaysShow: number
  /** 1=启用 0=停用 */
  status: number
  createdAt: string
}

/** 菜单树节点（GET /menus/tree，角色分配权限时勾选用） */
export interface MenuTreeNode extends SysMenu {
  children: MenuTreeNode[]
}

/** 菜单列表查询参数 */
export interface MenuListQuery {
  keyword?: string
  status?: number | null
}

/** 新增/修改菜单的请求体 */
export interface MenuSaveRequest {
  parentId: number
  menuName: string
  menuType: MenuType
  path: string | null
  component: string | null
  redirect: string | null
  icon: string | null
  permission: string | null
  sortOrder: number
  visible: number
  keepAlive: number
  alwaysShow: number
  status: number
}

/* ------------------------------------------------------------------ */
/* 7.3 用户                                                             */
/* ------------------------------------------------------------------ */

/** 用户身上的角色（精简版） */
export interface UserRole {
  id: number
  roleCode: string
  roleName: string
}

/** 用户对象 */
export interface SysUser {
  id: number
  username: string
  nickname: string
  email: string
  phone: string
  avatar: string
  deptId: number | null
  deptName: string | null
  /** 1=启用 0=停用 */
  status: number
  remark: string
  lastLoginAt: string | null
  createdAt: string
  roles: UserRole[]
}

/** 用户列表查询参数 */
export interface UserListQuery {
  page: number
  pageSize: number
  keyword?: string
  status?: number | null
  deptId?: number | null
}

/** 新增用户请求体（password 只在新增时提交） */
export interface UserCreateRequest {
  username: string
  password: string
  nickname: string
  email: string
  phone: string
  deptId: number | null
  status: number
  remark: string
  /** 选中的角色 id；后端若忽略该字段，可用「分配角色」接口补设 */
  roleIds?: number[]
}

/** 修改用户请求体（不含密码） */
export interface UserUpdateRequest {
  nickname: string
  email: string
  phone: string
  deptId: number | null
  status: number
  remark: string
}

/** 重置密码请求体 */
export interface ResetPasswordRequest {
  password: string
}

/** 分配角色请求体（PUT /users/{id}/roles） */
export interface AssignUserRolesRequest {
  roleIds: number[]
}

/* ------------------------------------------------------------------ */
/* 7.4 角色                                                             */
/* ------------------------------------------------------------------ */

/** 角色对象 */
export interface SysRole {
  id: number
  roleCode: string
  roleName: string
  status: number
  remark: string
  /** 该角色下的用户数量 */
  userCount: number
  createdAt: string
}

/** 角色列表查询参数 */
export interface RoleListQuery {
  page: number
  pageSize: number
  keyword?: string
  status?: number | null
}

/** 新增/修改角色请求体 */
export interface RoleSaveRequest {
  roleCode: string
  roleName: string
  status: number
  remark: string
}

/** GET /roles/{id}/menus 返回体 */
export interface RoleMenusResult {
  menuIds: number[]
}

/** PUT /roles/{id}/menus 请求体 */
export interface AssignRoleMenusRequest {
  menuIds: number[]
}

/* ------------------------------------------------------------------ */
/* 7.5 字典                                                             */
/* ------------------------------------------------------------------ */

/** 字典类型对象 */
export interface DictType {
  id: number
  dictName: string
  dictType: string
  status: number
  remark: string
  createdAt: string
}

/** 字典数据对象 */
export interface DictItem {
  id: number
  dictType: string
  label: string
  value: string
  sortOrder: number
  status: number
  remark: string
}

/** 字典类型列表查询参数 */
export interface DictTypeListQuery {
  page: number
  pageSize: number
  keyword?: string
  status?: number | null
}

/** 字典数据列表查询参数 */
export interface DictItemListQuery {
  page: number
  pageSize: number
  dictType?: string
  keyword?: string
}

/** 新增/修改字典类型请求体 */
export interface DictTypeSaveRequest {
  dictName: string
  dictType: string
  status: number
  remark: string
}

/** 新增/修改字典数据请求体 */
export interface DictItemSaveRequest {
  dictType: string
  label: string
  value: string
  sortOrder: number
  status: number
  remark: string
}

/* ------------------------------------------------------------------ */
/* 7.6 参数配置                                                         */
/* ------------------------------------------------------------------ */

/** 参数配置对象 */
export interface SysConfig {
  id: number
  configKey: string
  configValue: string
  configName: string
  remark: string
}

/** 参数列表查询参数 */
export interface ConfigListQuery {
  page: number
  pageSize: number
  keyword?: string
}

/** 新增/修改参数请求体 */
export interface ConfigSaveRequest {
  configKey: string
  configValue: string
  configName: string
  remark: string
}

/* ------------------------------------------------------------------ */
/* 7.7 仪表盘                                                           */
/* ------------------------------------------------------------------ */

/** 操作日志对象（来自 analytics 数据源） */
export interface OperationLog {
  id: number
  username: string
  module: string
  action: string
  method?: string
  path: string
  ip?: string
  params?: string
  /** 1=成功 0=失败 */
  success: number
  durationMs: number
  createdAt: string
}

/** GET /dashboard/summary 返回体 */
export interface DashboardSummary {
  userCount: number
  roleCount: number
  menuCount: number
  deptCount: number
  dictCount: number
  configCount: number
  recentOperationLogs: OperationLog[]
}

/* ------------------------------------------------------------------ */
/* 7.8 操作日志                                                         */
/* ------------------------------------------------------------------ */

/** 操作日志列表查询参数 */
export interface OperationLogListQuery {
  page: number
  pageSize: number
  keyword?: string
  /** 1=只看成功 0=只看失败；不传=全部 */
  success?: number | null
}

/* ------------------------------------------------------------------ */
/* 7.9 健康检查                                                         */
/* ------------------------------------------------------------------ */

/** 数据源健康状态 */
export interface DatasourceHealth {
  name: string
  kind: string
  ok: boolean
}

/** GET /health 返回体 */
export interface HealthInfo {
  status: string
  version: string
  datasources: DatasourceHealth[]
}

/* ------------------------------------------------------------------ */
/* 部门（CONTRACT 未定义专用接口，属于"尽力而为"的兼容层）                 */
/* ------------------------------------------------------------------ */

/**
 * 部门下拉选项。
 * 注意：CONTRACT 第 7 节**没有**定义部门接口，但 sys_dept 表存在且用户表带 deptId，
 * 因此前端用一个"能取到就用、取不到就降级"的兼容层（见 src/api/dept.ts）。
 */
export interface DeptOption {
  id: number
  parentId: number
  deptName: string
  children?: DeptOption[]
}

/* ------------------------------------------------------------------ */
/* 7.10 监控大屏                                                       */
/* ------------------------------------------------------------------ */

/** 大屏顶部核心指标 */
export interface ScreenTotals {
  /** 在线用户数（真实） */
  onlineUsers: number
  /** 请求总数（真实） */
  totalRequests: number
  /** 错误率百分比（真实） */
  errorRate: number
  /** 平均响应耗时毫秒（真实） */
  avgResponseMs: number
  /** CPU 占用率百分比（模拟） */
  cpuUsage: number
  /** 内存占用率百分比（模拟） */
  memoryUsage: number
  /** 系统运行时长（小时，模拟） */
  uptimeHours: number
}

/** 趋势图数据 */
export interface ScreenTrend {
  /** X 轴标签（小时） */
  labels: string[]
  /** 访问量 */
  visits: number[]
  /** 错误数 */
  errors: number[]
}

/** 名称 + 数值的一组数据（排行 / 分布共用） */
export interface ScreenNameValue {
  names: string[]
  values: number[]
}

/** 地区分布项 */
export interface ScreenRegion {
  name: string
  value: number
  /** 占比百分比 */
  rate: number
}

/** 告警项 */
export interface ScreenAlert {
  id: number
  /** critical 严重 / warning 警告 / info 提示 */
  level: 'critical' | 'warning' | 'info'
  title: string
  source: string
  time: string
}

/** 服务状态项 */
export interface ScreenService {
  name: string
  /** up 正常 / warn 预警 / down 故障 */
  status: 'up' | 'warn' | 'down'
  qps: number
  responseMs: number
  /** 可用率百分比 */
  uptime: number
}

/** GET /screen/overview 返回体 */
export interface ScreenOverview {
  /** 数据生成时间 */
  updatedAt: string
  totals: ScreenTotals
  trend: ScreenTrend
  ranking: ScreenNameValue
  distribution: ScreenNameValue
  regions: ScreenRegion[]
  alerts: ScreenAlert[]
  services: ScreenService[]
  /** 最近操作日志（真实数据） */
  logs: OperationLog[]
}
