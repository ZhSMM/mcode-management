<!--
  在架构中的位置：内容区（页面真正渲染的地方）。
  初学者先看这里：
    <router-view> 是"路由出口"，具体渲染哪个组件由 Vue Router 决定。
    这里额外做了一件事：**按路由 meta.keepAlive 决定要不要缓存组件**。
    缓存的好处是：在"用户管理"和"角色管理"之间来回切换时，
    用户管理页的搜索条件、滚动位置都还在，不用重新请求数据。
  用到的 API / 关键概念：
    - <router-view v-slot="{ Component, route }">：作用域插槽写法，拿到当前组件和路由；
    - <keep-alive>：缓存组件实例；
    - :key="route.path"：用路径当 key，不同页面各缓存一份。
-->
<template>
  <section class="app-main">
    <router-view v-slot="{ Component, route }">
      <!-- 需要缓存的页面 -->
      <keep-alive v-if="route.meta.keepAlive">
        <component :is="Component" :key="route.path" />
      </keep-alive>
      <!-- 不需要缓存的页面 -->
      <component v-else :is="Component" :key="route.path" />
    </router-view>
  </section>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：内容区组件（被 Layout 使用）。
 * 初学者先看这里：本组件本身没有逻辑，只是对 <router-view> 做了一层"缓存策略"的包装。
 * 用到的 API / 关键概念：路由的 meta.keepAlive 字段（由后端 sys_menu.keep_alive 决定）。
 */
</script>

<style scoped>
.app-main {
  flex: 1;
  min-height: 0;
  overflow: auto;
}
</style>
