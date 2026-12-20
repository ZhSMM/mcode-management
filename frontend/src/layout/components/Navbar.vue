<!--
  在架构中的位置：顶部导航栏。
  初学者先看这里：
    左边是"折叠按钮 + 面包屑"，右边是"主题切换 + 用户菜单"。
    退出登录就在这里，它会同时清掉用户状态和动态路由。
  用到的 API / 关键概念：
    - el-dropdown：下拉菜单（个人中心 / 退出登录）；
    - Pinia store：读写用户信息与界面偏好。
-->
<template>
  <header class="app-navbar">
    <div class="app-navbar__left">
      <el-button text class="app-navbar__collapse-btn" @click="appStore.toggleSidebar()">
        <el-icon>
          <component :is="appStore.sidebarCollapsed ? 'Expand' : 'Fold'" />
        </el-icon>
      </el-button>
    </div>

    <div class="app-navbar__right">
      <el-tooltip content="切换主题" placement="bottom">
        <el-button text @click="appStore.toggleTheme()">
          <el-icon><component :is="appStore.theme === 'dark' ? 'Sunny' : 'Moon'" /></el-icon>
        </el-button>
      </el-tooltip>

      <el-dropdown trigger="click" @command="handleCommand">
        <span class="app-navbar__user">
          <el-avatar :size="30" :src="userStore.user?.avatar || undefined">
            {{ avatarText }}
          </el-avatar>
          <span class="app-navbar__username">{{ userStore.displayName }}</span>
          <el-icon><ArrowDown /></el-icon>
        </span>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item command="profile">
              <el-icon><User /></el-icon>个人中心
            </el-dropdown-item>
            <el-dropdown-item command="logout" divided>
              <el-icon><SwitchButton /></el-icon>退出登录
            </el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>
  </header>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：顶部导航栏（全局组件）。
 *
 * 初学者先看这里：
 *   退出登录要做三件事，一件都不能少：
 *     1. 通知后端（POST /auth/logout）；
 *     2. 清掉本地的 token / 用户信息 / 动态路由（否则下一个人登录会看到上一个人的菜单）；
 *     3. 跳回登录页。
 *
 * 用到的 API / 关键概念：
 *   - `useRouter()`：拿到路由实例，用来跳转；
 *   - `el-dropdown` 的 `command` 事件：点击菜单项时把 command 值抛出来。
 */
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { ArrowDown, SwitchButton, User } from '@element-plus/icons-vue'
import { ElMessageBox } from 'element-plus'
import { useAppStore, usePermissionStore, useUserStore } from '@/store'

const appStore = useAppStore()
const userStore = useUserStore()
const permissionStore = usePermissionStore()
const router = useRouter()

/** 头像占位文字：取昵称第一个字，没有昵称就取账号第一个字 */
const avatarText = computed(() => {
  const name = userStore.user?.nickname || userStore.user?.username || '?'
  return name.charAt(0)
})

/** 下拉菜单点击处理 */
async function handleCommand(command: string): Promise<void> {
  if (command === 'profile') {
    router.push('/profile')
    return
  }

  if (command === 'logout') {
    try {
      await ElMessageBox.confirm('确定要退出登录吗？', '提示', {
        type: 'warning',
        confirmButtonText: '退出',
        cancelButtonText: '取消'
      })
    } catch {
      // 用户点了"取消"，什么也不做
      return
    }

    await userStore.logout()
    // 动态路由必须一起清空，否则换成别的账号登录会看到旧菜单
    permissionStore.reset()
    router.replace('/login')
  }
}
</script>

<style scoped>
.app-navbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: var(--app-navbar-height);
  padding: 0 16px;
  background-color: var(--app-bg-container);
  border-bottom: 1px solid var(--app-border-light);
}

.app-navbar__left,
.app-navbar__right {
  display: flex;
  align-items: center;
  gap: 8px;
}

.app-navbar__user {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
  outline: none;
}

.app-navbar__username {
  font-size: 14px;
}
</style>
