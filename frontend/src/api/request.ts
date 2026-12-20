/**
 * 在架构中的位置：前端**唯一**的 HTTP 出口。所有接口调用都必须经过这个文件。
 *
 * 初学者先看这里：
 *   本文件只做三件事，业务代码完全不用关心它们：
 *   1. **请求拦截器**：每次发请求前自动带上 `Authorization: Bearer <token>`；
 *   2. **响应拦截器**：后端统一返回 `{ code, message, data }`，
 *      这里自动把 `code === 0` 的响应**拆包**成 `data` 返回给业务代码；
 *      失败时弹出 `message` 提示并 reject。
 *   3. **401 处理**：token 失效 / 未登录时，清掉本地 token 并跳转到登录页，
 *      同时把用户原本要去的路径放进 `?redirect=`，登录后原路返回。
 *
 * 用到的 API / 关键概念：
 *   - axios 拦截器（interceptor）：在请求发出前 / 响应回来后"挂钩"一段统一逻辑；
 *   - `import.meta.env.VITE_API_BASE_URL`：环境变量，见 .env.development / .env.production；
 *   - `AxiosRequestConfig`：axios 的请求配置对象，我们额外扩展了一个 `silent` 字段，
 *     用来告诉拦截器"这次请求失败了别弹提示"（例如部门列表这种可选数据）。
 */
import axios, {
  type AxiosError,
  type AxiosInstance,
  type AxiosRequestConfig,
  type AxiosResponse
} from 'axios'
import { ElMessage } from 'element-plus'
import type { ApiResult } from '@/types/api'
import { clearToken, getToken } from '@/utils/token'

/** 扩展后的请求配置：比 axios 原生多一个 `silent` 开关 */
export interface RequestOptions extends AxiosRequestConfig {
  /** 为 true 时，失败不弹 ElMessage（由调用方自己处理提示） */
  silent?: boolean
}

/**
 * 业务代码实际拿到的 axios 实例。
 *
 * 为什么需要这个类型？
 *   axios 自带的类型认为 `get<T>()` 返回的是 `Promise<AxiosResponse<T>>`，
 *   但我们的响应拦截器已经把 `AxiosResponse` 拆包成了 `T`，
 *   所以要在这里"骗"一下 TypeScript，让业务代码写 `const user = await getUser()` 就能直接拿到对象。
 *   这是社区通用的做法（vue-element-admin 也是这么写的）。
 */
export interface RequestInstance {
  get<T = unknown>(url: string, config?: RequestOptions): Promise<T>
  post<T = unknown>(url: string, data?: unknown, config?: RequestOptions): Promise<T>
  put<T = unknown>(url: string, data?: unknown, config?: RequestOptions): Promise<T>
  delete<T = unknown>(url: string, config?: RequestOptions): Promise<T>
}

/** 401 时的统一处理回调，由 main.ts 注入（避免 request.ts 反向依赖 router 造成循环引用） */
let unauthorizedHandler: (() => void) | null = null

/**
 * 注册 401 处理函数。
 * 做什么：把"收到 401 该怎么办"的决定权交给应用层。
 * 为什么：request.ts 如果直接 import router，而 router 又 import store、store 又 import api，
 *       就会形成循环依赖，模块初始化顺序会出问题。
 */
export function setUnauthorizedHandler(handler: () => void): void {
  unauthorizedHandler = handler
}

/** 读取请求配置上的 silent 标记（axios 的 config 类型里没有这个自定义字段） */
function isSilent(config: unknown): boolean {
  if (config && typeof config === 'object' && 'silent' in config) {
    return Boolean((config as RequestOptions).silent)
  }
  return false
}

/** 从错误响应里尽量提取后端给的中文提示 */
function extractErrorMessage(error: AxiosError<ApiResult<unknown>>): string {
  const body = error.response?.data
  if (body && typeof body === 'object' && typeof body.message === 'string' && body.message) {
    return body.message
  }
  if (error.code === 'ECONNABORTED') return '请求超时，请稍后重试'
  return error.message || '网络异常，请检查后端服务是否启动'
}

/** axios 实例：baseURL 来自环境变量，开发/生产都是 /api */
const http: AxiosInstance = axios.create({
  baseURL: import.meta.env.VITE_API_BASE_URL || '/api',
  timeout: 15000
})

/* ------------------------------------------------------------------ */
/* 请求拦截器：注入 Authorization 头                                        */
/* ------------------------------------------------------------------ */
http.interceptors.request.use(
  (config) => {
    const token = getToken()
    // 有 token 才注入，避免给公开接口（登录、健康检查）带上无意义的请求头
    if (token) {
      config.headers.set('Authorization', `Bearer ${token}`)
    }
    return config
  },
  (error) => Promise.reject(error)
)

/* ------------------------------------------------------------------ */
/* 响应拦截器：拆包 + 错误提示 + 401 处理                                 */
/* ------------------------------------------------------------------ */

/**
 * 成功回调：把统一响应格式拆包。
 *
 * 做什么：HTTP 2xx 且 body.code === 0 → 返回 body.data；否则弹提示并 reject。
 * 为什么返回类型写 AxiosResponse：
 *   axios 的类型系统要求响应拦截器返回 AxiosResponse，
 *   但我们运行时返回的是"业务数据"。这里用一次类型断言"骗"过类型检查，
 *   再由 RequestInstance 接口把对外暴露的类型修正回来（见本文件顶部说明）。
 */
function handleResponse(response: AxiosResponse): AxiosResponse {
  const body = response.data as ApiResult<unknown> | undefined

  // 后端约定：HTTP 2xx 且 code === 0 才算成功，直接把 data 交给业务代码
  if (body && typeof body === 'object' && 'code' in body && body.code === 0) {
    return body.data as unknown as AxiosResponse
  }

  // HTTP 成功但业务码非 0：按失败处理
  const message =
    body && typeof body === 'object' && 'message' in body && body.message
      ? String(body.message)
      : '请求失败'
  if (!isSilent(response.config)) {
    ElMessage.error(message)
  }
  return Promise.reject(new Error(message)) as unknown as AxiosResponse
}

/**
 * 失败回调：统一处理 HTTP 错误。
 * 做什么：401 → 清 token + 触发跳转登录页；其它错误 → 弹出后端返回的中文提示。
 */
function handleError(error: AxiosError<ApiResult<unknown>>): Promise<never> {
  const status = error.response?.status

  // 401：未登录 / token 过期 / 失效
  if (status === 401) {
    clearToken()
    unauthorizedHandler?.()
    if (!isSilent(error.config)) {
      ElMessage.error(extractErrorMessage(error))
    }
    return Promise.reject(error)
  }

  if (!isSilent(error.config)) {
    ElMessage.error(extractErrorMessage(error))
  }
  return Promise.reject(error)
}

http.interceptors.response.use(handleResponse, handleError)

/**
 * 对外暴露的请求实例。
 *
 * 为什么还要再断言一次：
 *   axios 自带的类型认为 get<T>() 返回 Promise<AxiosResponse<T>>，
 *   但我们的响应拦截器已经把 AxiosResponse 拆包成了 T，
 *   所以这里用 RequestInstance 重新声明正确的类型，
 *   业务代码写 `const user = await getUser()` 就能直接拿到对象。
 */
export const request = http as unknown as RequestInstance

export default request
