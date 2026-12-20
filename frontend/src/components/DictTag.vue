<!--
  在架构中的位置：通用状态标签组件。
  初学者先看这里：
    后端用 0/1 表示"停用/启用"，页面上要显示成不同颜色的标签，
    这个组件把"值 → 颜色 + 文案"的映射集中在一处，避免每个页面重复写。
  用到的 API / 关键概念：
    - el-tag：Element Plus 的标签组件；
    - computed：根据 props 派生出要显示的文字与颜色类型。
-->
<template>
  <el-tag :type="tagType" size="small" effect="light">{{ tagText }}</el-tag>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：通用状态标签。
 * 初学者先看这里：
 *   value 传数字（0/1）或字符串都行，只要在 texts 映射里能查到就显示对应文案，
 *   查不到就原样显示，避免出现空白标签。
 * 用到的 API / 关键概念：
 *   - el-tag 的 type：success / warning / danger / info / primary。
 */
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    /** 状态值，如 1 / 0 */
    value: number | string
    /** 自定义文案映射，键是状态值 */
    texts?: Record<string, string>
    /** 文案映射的默认值 */
    fallback?: string
  }>(),
  {
    texts: () => ({ '1': '启用', '0': '停用' }),
    fallback: '未知'
  }
)

/** 显示的文案 */
const tagText = computed(() => props.texts[String(props.value)] ?? props.fallback)

/** 标签颜色：1=成功(绿)、0=危险(红)、其它=信息(灰) */
const tagType = computed(() => {
  const key = String(props.value)
  if (key === '1') return 'success'
  if (key === '0') return 'danger'
  return 'info'
})
</script>
