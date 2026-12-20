<!--
  在架构中的位置：面包屑导航（显示"当前页面的层级路径"）。
  初学者先看这里：
    例如：首页 / 系统管理 / 用户管理。
    数据来自路由的 matched 数组（当前 URL 匹配到的所有路由记录），
    每一层都带 meta.title，所以直接读标题即可。
  用到的 API / 关键概念：
    - `route.matched`：从根路由到当前页面的路由记录数组；
    - 最后一层一般不可点击（就是当前页）。
-->
<template>
  <div class="app-breadcrumb">
    <el-breadcrumb separator="/">
      <el-breadcrumb-item v-for="(crumb, index) in crumbs" :key="crumb.path">
        <span
          v-if="index === crumbs.length - 1"
          class="app-breadcrumb__current"
        >{{ crumb.title }}</span>
        <a v-else class="app-breadcrumb__link" @click.prevent="handleClick(crumb.path)">
          {{ crumb.title }}
        </a>
      </el-breadcrumb-item>
    </el-breadcrumb>
  </div>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：面包屑组件（全局）。
 *
 * 初学者先看这里：
 *   matched 里的记录是"从外到内"的：先是 Layout（没有标题），
 *   再是 /system（系统管理），最后是 /system/user（用户管理）。
 *   我们把有标题的记录挑出来，再把相对路径拼成完整路径即可。
 *
 * 用到的 API / 关键概念：
 *   - `useRoute()`：拿到当前路由对象（响应式）。
 */
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

interface Crumb {
  title: string
  path: string
}

const route = useRoute()
const router = useRouter()

/** 面包屑列表 */
const crumbs = computed<Crumb[]>(() => {
  const result: Crumb[] = []
  let accumulated = ''

  route.matched.forEach((record) => {
    const title = record.meta?.title as string | undefined
    if (!title) return

    // 拼接完整路径：根路由是绝对路径，子路由是相对路径
    const path = record.path.startsWith('/')
      ? record.path
      : `${accumulated.replace(/\/$/, '')}/${record.path}`
    accumulated = path

    // 去掉连续重复的标题（顶层菜单被包了一层 Layout 时父子标题相同）
    if (result.length > 0 && result[result.length - 1].title === title) return

    result.push({ title, path })
  })

  return result
})

/** 点击面包屑跳转 */
function handleClick(path: string): void {
  if (path && path !== route.path) {
    router.push(path)
  }
}
</script>

<style scoped>
.app-breadcrumb {
  padding: 10px 16px;
  background-color: var(--app-bg-container);
  border-bottom: 1px solid var(--app-border-light);
}

.app-breadcrumb__link {
  color: var(--app-text-regular);
  cursor: pointer;
}

.app-breadcrumb__link:hover {
  color: var(--app-primary-color);
}

.app-breadcrumb__current {
  color: var(--app-text-primary);
}
</style>
