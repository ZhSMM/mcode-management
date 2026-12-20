<!--
  在架构中的位置：404 页面（静态路由 /404）。
  初学者先看这里：
    本页做什么：告诉用户"你访问的地址不存在"，并给一个回首页的按钮。
    什么时候会看到它：
      1. 手动输入了一个不存在的地址；
      2. 访问了当前账号没有权限的地址（路由守卫 + 兜底路由会跳到这里）。
    想改 X 该动哪里：文案改模板，样式改 <style>。
  用到的 API / 关键概念：
    - useRouter：跳回首页。
-->
<template>
  <div class="error-page">
    <div class="error-page__code">404</div>
    <p class="error-page__title">抱歉，你访问的页面不存在或没有访问权限</p>
    <p class="error-page__desc">
      请检查地址是否正确，或者返回首页继续操作。
    </p>
    <el-button type="primary" @click="goHome">返回首页</el-button>
  </div>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：404 错误页组件。
 * 初学者先看这里：这是一个纯静态页面，没有任何接口调用。
 * 用到的 API / 关键概念：useRouter 的 push 方法。
 */
import { useRouter } from 'vue-router'

const router = useRouter()

/** 回到首页 */
function goHome(): void {
  router.push('/')
}
</script>

<style scoped>
.error-page {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 100%;
  min-height: 400px;
  padding: 40px 20px;
  text-align: center;
}

.error-page__code {
  font-size: 96px;
  font-weight: 700;
  line-height: 1;
  color: var(--app-primary-color);
}

.error-page__title {
  margin: 16px 0 8px;
  font-size: 18px;
  color: var(--app-text-primary);
}

.error-page__desc {
  margin: 0 0 20px;
  font-size: 13px;
  color: var(--app-text-secondary);
}
</style>
