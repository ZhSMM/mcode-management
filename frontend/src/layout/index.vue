<!--
  在架构中的位置：后台整体框架（Layout）。
  初学者先看这里：
    登录之后的��有页面都被这个布局包着：左边是菜单（Sidebar），右边是
    顶部导航（Navbar）+ 内容区（AppMain）。
    后端下发的目录型菜单（component = "Layout"）就是映射到这个组件的，
    也就是说：**这个 Layout 是"菜单目录"，不是"某个菜单项"**。
  用到的 API / 关键概念：
    - <router-view>：动态路由已经由 guard 注册好了，这里只负责渲染；
    - Pinia 的 useAppStore：控制侧边栏折叠与主题。
-->
<template>
  <div class="app-layout" :class="{ 'app-layout--dark': appStore.theme === 'dark' }">
    <!-- 左侧菜单区 -->
    <aside class="app-layout__sidebar" :style="{ width: appStore.sidebarWidth }">
      <Sidebar />
    </aside>

    <!-- 右侧主区域 -->
    <div class="app-layout__body">
      <!-- 顶部导航栏 -->
      <Navbar />
      <!-- 面包屑导航 -->
      <Breadcrumb />
      <!-- 页面内容 -->
      <AppMain />
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：后台布局容器，被"目录型菜单"（component = Layout）使用。
 *
 * 初学者先看这里：
 *   布局本身不含业务逻辑，只做三件事：
 *     1. 左侧固定一个 Sidebar（菜单）；
 *     2. 右侧是 Navbar（顶部）+ AppMain（内容）；
 *     3. 侧边栏的宽度跟着 app store 走，折叠时变窄。
 *
 * 用到的 API / 关键概念：
 *   - Pinia `useAppStore()`：读取/修改界面偏好状态；
 *   - CSS flex 布局：`.app-layout` 是横向 flex，`.app-layout__body` 占满剩余空间。
 */
import { useAppStore } from '@/store'
import AppMain from './components/AppMain.vue'
import Breadcrumb from './components/Breadcrumb.vue'
import Navbar from './components/Navbar.vue'
import Sidebar from './components/Sidebar.vue'

const appStore = useAppStore()
</script>

<style scoped>
.app-layout {
  display: flex;
  height: 100%;
  overflow: hidden;
  background-color: var(--app-bg-page);
}

.app-layout__sidebar {
  flex-shrink: 0;
  height: 100%;
  overflow: hidden;
  background-color: var(--app-bg-container);
  border-right: 1px solid var(--app-border-light);
  transition: width 0.25s;
}

.app-layout__body {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  height: 100%;
}

/* 深色主题：只覆盖容器与卡片背景，Element Plus 组件保持浅色以保证可读性 */
.app-layout--dark {
  --app-bg-page: #1d1e1f;
  --app-bg-container: #242526;
  --app-text-primary: #e5eaf3;
  --app-text-regular: #c0c4cc;
  --app-border-light: #363637;
}
</style>
