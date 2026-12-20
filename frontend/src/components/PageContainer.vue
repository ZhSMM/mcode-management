<!--
  在架构中的位置：通用页面容器组件。
  初学者先看这里：
    统一所有业务页面的外观：顶部标题 + 右上角操作区 + 内容区。
    用它之后，每个业务页只需关心"表格和表单"，不用再写标题栏的 CSS。
  用到的 API / 关键概念：
    - 具名插槽（slot）：父组件通过 <template #extra> 把按钮塞进右上角。
-->
<template>
  <div class="page-container">
    <div v-if="title || $slots.extra" class="page-container__header">
      <h2 class="page-container__title">{{ title }}</h2>
      <div class="page-container__extra">
        <slot name="extra" />
      </div>
    </div>
    <div class="page-container__body">
      <slot />
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：通用页面容器。
 * 初学者先看这里：
 *   这是一个"纯展示"组件：没有状态、没有接口调用，只有 props 和插槽。
 *   插槽（slot）就是"父组件往子组件里塞内容"的机制。
 * 用到的 API / 关键概念：
 *   - defineProps：声明组件可以接收的属性；
 *   - $slots：模板里访问父组件传进来的插槽内容。
 */
defineProps<{
  /** 页面标题 */
  title?: string
}>()
</script>

<style scoped>
.page-container {
  padding: 16px;
}

.page-container__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}

.page-container__title {
  margin: 0;
  font-size: 18px;
  font-weight: 600;
  color: var(--app-text-primary);
}

.page-container__extra {
  display: flex;
  align-items: center;
  gap: 8px;
}
</style>
