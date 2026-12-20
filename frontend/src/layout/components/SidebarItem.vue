<!--
  在架构中的位置：侧边栏里的**单个菜单项**（可递归）。
  初学者先看这里：
    后端菜单是树形的（目录 → 菜单 → 按钮），这里用「组件自己引用自己」的方式
    递归渲染：Vue 的 <script setup> 里，文件名就是组件名，
    所以本组件的模板里可以直接写 <SidebarItem>。
  用到的 API / 关键概念：
    - 目录（component = "Layout"）→ 渲染成 el-sub-menu（可展开的分组）；
    - 菜单（component = "views/xxx/index"）→ 渲染成 el-menu-item（可点击的叶子节点）；
    - alwaysShow = false 且只有一个子菜单时 → 直接显示那个子菜单（自动折叠）。
-->
<template>
  <!-- 目录：下面还有子菜单 -->
  <el-sub-menu v-if="isDirectory && visibleChildren.length > 0 && !collapseSingle" :index="fullPath">
    <template #title>
      <el-icon v-if="iconName"><component :is="iconName" /></el-icon>
      <span>{{ title }}</span>
    </template>
    <SidebarItem
      v-for="child in visibleChildren"
      :key="child.name"
      :item="child"
      :base-path="fullPath"
    />
  </el-sub-menu>

  <!-- 目录但只有一个子菜单且 alwaysShow = false：直接显示子菜单（自动折叠） -->
  <SidebarItem
    v-else-if="isDirectory && visibleChildren.length === 1 && !collapseSingle"
    :item="visibleChildren[0]"
    :base-path="fullPath"
  />

  <!-- 叶子菜单：可点击跳转 -->
  <el-menu-item v-else-if="!isDirectory" :index="fullPath">
    <el-icon v-if="iconName"><component :is="iconName" /></el-icon>
    <template #title>{{ title }}</template>
  </el-menu-item>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：侧边栏菜单项（递归渲染菜单树）。
 *
 * 初学者先看这里：
 *   关键是把「后端的相对路径」拼成「前端的完整路径」：
 *     目录 /system + 子菜单 user  →  /system/user
 *   因为 el-menu 的 index 必须和路由 path 完全一致，点击时才能正确跳转并高亮。
 *
 * 用到的 API / 关键概念：
 *   - `props` + `defineProps`：父组件传数据给子组件；
 *   - `computed`：根据 props 派生出显示用的数据（响应式）。
 */
import { computed } from 'vue'
import type { BackendRoute } from '@/types/api'
import { hasIcon } from '@/utils/icon'

const props = defineProps<{
  /** 当前菜单节点 */
  item: BackendRoute
  /** 父级路径，用于拼接子菜单的完整路径 */
  basePath: string
}>()

/** 菜单标题 */
const title = computed(() => props.item.meta?.title || props.item.name)

/** 图标名（后端下发的是 Element Plus 图标组件名），校验存在才渲染 */
const iconName = computed(() => {
  const icon = props.item.meta?.icon
  return hasIcon(icon) ? icon : ''
})

/** 是否是目录：后端把目录的 component 固定写成 "Layout" */
const isDirectory = computed(() => props.item.component === 'Layout')

/** 可见的子菜单（hidden = true 的不显示在侧边栏，但路由依然注册） */
const visibleChildren = computed<BackendRoute[]>(() =>
  (props.item.children ?? []).filter((child) => !child.meta?.hidden)
)

/**
 * 是否"自动折叠"：只有一个子菜单且 alwaysShow = false 时，
 * 不显示父级目录，直接把子菜单提到上一层（后台系统常见做法）。
 */
const collapseSingle = computed(
  () => visibleChildren.value.length === 1 && !props.item.meta?.alwaysShow
)

/** 当前节点的完整路径 */
const fullPath = computed(() => {
  const path = props.item.path ?? ''
  if (!path) return props.basePath
  if (path.startsWith('/')) return path
  return `${props.basePath.replace(/\/$/, '')}/${path}`
})
</script>
