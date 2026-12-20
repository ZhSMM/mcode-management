<!--
  在架构中的位置：登录页（静态路由 /login）。
  初学者先看这里：
    本页做什么：收集账号密码 → 调 POST /api/auth/login → 成功后跳转到
    "用户原本想去的页面"（地址栏上的 ?redirect= 参数）或首页。
    关键字段说明：
      username / password —— 与后端 LoginRequest 字段一一对应，不能改名；
      redirect —— 路由查询参数，由路由守卫在未登录时自动带上。
    想改 X 该动哪里：
      想改登录接口 → src/api/auth.ts 的 login()；
      想改表单校验规则 → 本文件 rules；
      想改登录后的跳转规则 → 本文件 handleLogin() 里的 redirect 取值。
  用到的 API / 关键概念：
    - el-form + el-form-item + rules：表单与校验规则；
    - POST /api/auth/login：登录接口，成功后返回 token；
    - useRoute() / useRouter()：读取查询参数、执行跳转。
-->
<template>
  <div class="login-page">
    <div class="login-page__card">
      <div class="login-page__header">
        <el-icon class="login-page__logo" :size="36"><Platform /></el-icon>
        <h1 class="login-page__title">MCode 管理框架</h1>
        <p class="login-page__subtitle">Vue3 + TypeScript + Element Plus</p>
      </div>

      <el-form
        ref="formRef"
        :model="form"
        :rules="rules"
        label-width="0"
        size="large"
        @submit.prevent="handleLogin"
      >
        <el-form-item prop="username">
          <el-input v-model="form.username" placeholder="请输入账号" :prefix-icon="User" clearable />
        </el-form-item>

        <el-form-item prop="password">
          <el-input
            v-model="form.password"
            type="password"
            placeholder="请输入密码"
            :prefix-icon="Lock"
            show-password
            @keyup.enter="handleLogin"
          />
        </el-form-item>

        <el-button type="primary" class="login-page__submit" :loading="loading" @click="handleLogin">
          登 录
        </el-button>
      </el-form>

      <p class="login-page__tip">默认账号：admin　默认密码：admin123456</p>
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：登录页组件。
 *
 * 初学者先看这里：
 *   登录成功后做了两件事：
 *     1. `userStore.login()` 把 token 存进 localStorage；
 *     2. `router.replace(redirect)` 跳走 —— 这一次跳转会被路由守卫接住，
 *        守卫再去拉 /auth/profile 和 /menus/routes，把动态路由注册好。
 *   所以登录成功后侧边栏才会"自动出现"，这都是路由守卫干的活。
 *
 * 用到的 API / 关键概念：
 *   - Pinia 的 user store：保存 token；
 *   - 表单校验：validate() 返回 Promise，校验不通过会 reject。
 */
import { reactive, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Lock, Platform, User } from '@element-plus/icons-vue'
import type { FormInstance, FormRules } from 'element-plus'
import { useUserStore } from '@/store'

/** 表单组件实例（用于调用 validate） */
const formRef = ref<FormInstance>()
/** 登录中状态，防止用户连点 */
const loading = ref(false)

/** 表单数据：字段名必须与后端 LoginRequest 一致 */
const form = reactive({
  username: 'admin',
  password: ''
})

/** 校验规则 */
const rules: FormRules = {
  username: [{ required: true, message: '请输入账号', trigger: 'blur' }],
  password: [{ required: true, message: '请输入密码', trigger: 'blur' }]
}

const userStore = useUserStore()
const router = useRouter()
const route = useRoute()

/**
 * 从路由查询参数里取 redirect（用户原本想访问的地址）。
 * 做什么：route.query.redirect 可能是 string / string[] / null，这里统一转成字符串。
 * 为什么：直接 `route.query.redirect as string` 在类型上不严谨，数组时会出问题。
 */
function getRedirectPath(): string {
  const raw = route.query.redirect
  if (typeof raw === 'string' && raw) return raw
  if (Array.isArray(raw) && typeof raw[0] === 'string' && raw[0]) return raw[0]
  return '/'
}

/**
 * 提交登录。
 * 做什么：校验表单 → 调登录接口 → 成功后跳转。
 * 为什么用 try/catch 包住：登录失败（账号不存在/密码错/账号停用）时
 *   后端返回 401 或 400，axios 拦截器已经统一弹了错误提示，这里只需要静默结束。
 */
async function handleLogin(): Promise<void> {
  if (!formRef.value || loading.value) return

  const valid = await formRef.value.validate().catch(() => false)
  if (!valid) return

  loading.value = true
  try {
    await userStore.login({ username: form.username, password: form.password })
    router.replace(getRedirectPath())
  } catch {
    // 错误提示由 axios 响应拦截器统一弹出，这里不再重复提示
  } finally {
    loading.value = false
  }
}
</script>

<style scoped>
.login-page {
  display: flex;
  align-items: center;
  justify-content: center;
  /* 用 min-height: 100vh 而不是 height: 100%：
     vh 是「视口高度」，不依赖父元素有没有确定高度，因此永远能铺满整屏。 */
  min-height: 100vh;
  background: linear-gradient(135deg, #4b7bec 0%, #3867d6 100%);
}

.login-page__card {
  width: 380px;
  padding: 36px 32px 28px;
  background-color: #fff;
  border-radius: 10px;
  box-shadow: 0 10px 40px rgba(0, 0, 0, 0.18);
}

.login-page__header {
  text-align: center;
  margin-bottom: 24px;
}

.login-page__logo {
  color: var(--app-primary-color);
}

.login-page__title {
  margin: 8px 0 4px;
  font-size: 20px;
}

.login-page__subtitle {
  margin: 0;
  font-size: 12px;
  color: var(--app-text-secondary);
}

.login-page__submit {
  width: 100%;
}

.login-page__tip {
  margin: 16px 0 0;
  text-align: center;
  font-size: 12px;
  color: var(--app-text-secondary);
}
</style>
