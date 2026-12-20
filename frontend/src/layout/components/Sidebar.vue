<!--
  在架构中的位置：侧边栏菜单容器。
  初学者先看这里：
    菜单数据来自后端下发的路由树（permission store 的 menuTree），
    **不是**写死在代码里的。用户在后台给角色分配了不同的菜单，
    重新登录后侧边栏就会跟着变 —— 这就是动态路由 + 动态菜单的意义。
  用到的 API / 关键概念：
    - el-menu：Element Plus 的菜单组件；
    - router 属性：开启后点击菜单项会自动跳转到对应路由（index 即路由路径）。
-->
<template>
  <div class="app-sidebar">
    <div class="app-sidebar__logo">
      <el-icon class="app-sidebar__logo-icon"><Platform /></el-icon>
      <span v-show="!appStore.sidebarCollapsed" class="app-sidebar__logo-text">MCode 管理框架</span>
    </div>

    <el-scrollbar class="app-sidebar__scroll">
      <el-menu
        :default-active="activeMenu"
        :collapse="appStore.sidebarCollapsed"
        :collapse-transition="false"
        unique-opened
        router
      >
        <SidebarItem v-for="item in menus" :key="item.name" :item="item" base-path="" />
      </el-menu>

      <el-empty v-if="menus.length === 0" description="当前账号没有可访问的菜单" :image-size="60" />
    </el-scrollbar>
  </div>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：侧边栏（菜单渲染）。
 *
 * 初学者先看这里：
 *   菜单数据流：
 *     后端 GET /api/menus/routes
 *        → permission store 的 menuTree
 *        → 过滤掉 meta.hidden = true 的项（隐藏菜单不显示，但路由仍然注册）
 *        → 交给 SidebarItem 递归渲染成多级菜单
 *
 * 用到的 API / 关键概念：
 *   - `route.path`：当前地址，用来高亮选中的菜单项；
 *   - `unique-opened`：同一时间只展开一个分组。
 */
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { Platform } from '@element-plus/icons-vue'
import { useAppStore, usePermissionStore } from '@/store'
import type { BackendRoute } from '@/types/api'
import SidebarItem from './SidebarItem.vue'

const appStore = useAppStore()
const permissionStore = usePermissionStore()
const route = useRoute()

/** 需要显示的顶级菜单（过滤掉隐藏的） */
const menus = computed<BackendRoute[]>(() =>
  (permissionStore.menuTree ?? []).filter((item) => !item.meta?.hidden)
)

/** 当前高亮的菜单项：与地址栏保持一致 */
const activeMenu = computed(() => route.path)
</script>

<style scoped>
.app-sidebar {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.app-sidebar__logo {
  display: flex;
  align-items: center;
  gap: 8px;
  height: var(--app-navbar-height);
  padding: 0 16px;
  font-weight: 600;
  font-size: 15px;
  color: var(--app-primary-color);
  border-bottom: 1px solid var(--app-border-light);
  white-space: nowrap;
  overflow: hidden;
}

.app-sidebar__logo-icon {
  font-size: 22px;
}

.app-sidebar__scroll {
  flex: 1;
  min-height: 0;
}

.app-sidebar :deep(.el-menu) {
  border-right: none;
}
</style>
