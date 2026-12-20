/**
 * 在架构中的位置：ECharts 的「按需注册」+ 一个可复用的组合式函数（Composable）。
 *
 * 初学者先看这里：
 *   这个文件解决两个问题：
 *   1. **按需引入**：ECharts 全量引入有 1MB+ 的体积，这里只注册用到的图表和组件
 *      （柱状图 / 折线图 / 饼图 / 仪表盘 / 雷达图），生产构建能小一大截。
 *   2. **生命周期管理**：ECharts 实例必须「创建 → 随窗口 resize 调整 → 组件销毁时 dispose」。
 *      少了最后一步，切换页面后内存会一直涨（Vue 里这是最常见的内存泄漏来源）。
 *      把这三件事封装成一个 `useECharts()`，每个页面只要调用一次就够了。
 *
 * 用到的 API / 关键概念：
 *   - `shallowRef`：图表实例不需要深层响应式（ECharts 内部结构很深，用 ref 会很慢）；
 *   - `onMounted` / `onBeforeUnmount`：Vue 生命周期钩子；
 *   - `ResizeObserver`：监听容器尺寸变化，比监听 window.resize 更准确
 *     （大屏是缩放显示的，容器尺寸变化 ≠ 窗口尺寸变化）。
 */
import { onBeforeUnmount, onMounted, shallowRef } from 'vue'
import type { EChartsOption } from 'echarts'
import * as echarts from 'echarts/core'
import { BarChart, GaugeChart, LineChart, PieChart, RadarChart } from 'echarts/charts'
import {
  GridComponent,
  LegendComponent,
  RadarComponent,
  TitleComponent,
  TooltipComponent
} from 'echarts/components'
import { CanvasRenderer } from 'echarts/renderers'

/* ------------------------------------------------------------------ */
/* 按需注册：只注册用到的图表类型与组件                                */
/* ------------------------------------------------------------------ */
echarts.use([
  BarChart,
  LineChart,
  PieChart,
  GaugeChart,
  RadarChart,
  GridComponent,
  TooltipComponent,
  LegendComponent,
  TitleComponent,
  RadarComponent,
  CanvasRenderer
])

/**
 * 大屏统一的图表配色（深色科技风）。
 *
 * 为什么放在这里而不是每个图表里各写一遍：统一配色是大屏的基本要求，
 * 同一套色板散落在各处很容易出现「这个蓝和那个蓝差了一点」的尴尬。
 */
export const SCREEN_COLORS = ['#22d3ee', '#38bdf8', '#818cf8', '#f472b6', '#fbbf24', '#34d399']

/**
 * 创建一个 ECharts 实例。
 *
 * 什么场景用这个而不是 `useECharts`？
 *   `useECharts` 适合「一个容器 = 一个图表」；
 *   但大屏上的仪表盘是用 `v-for` 动态生成 N 个容器的，
 *   容器数量在运行时才确定，没法用静态 ref 一次绑好，
 *   这时就用这个函数手动创建实例（记得自己 dispose）。
 */
export function initChart(el: HTMLDivElement): echarts.ECharts {
  return echarts.init(el, undefined, { renderer: 'canvas' })
}

/**
 * 图表容器引用。
 *
 * 为什么用这种「结构类型」而不是 `Ref<T>`：
 *   Vue 3.5 的 `useTemplateRef()` 返回的是 `Readonly<ShallowRef<T>>`，
 *   和普通 `Ref<T>` 不是同一个类型。这里只要求「有一个 value 属性」，
 *   两种 ref 都能传进来，调用方不用纠结类型细节。
 */
export type ElementRef = { readonly value: HTMLElement | null }

/**
 * 使用一个 ECharts 图表。
 *
 * @param elRef 图表容器的 DOM 引用（用 `useTemplateRef('xxx')` 拿）。
 * @param optionFactory 返回图表配置（Option）的函数。
 *   为什么用「函数」而不是直接传对象：数据是异步拿到的，
 *   每次刷新后要调用 `update()` 重新生成配置并 setOption，
 *   用函数可以让配置随数据变化重新计算。
 *
 * @returns 图表实例 + update（用新数据刷新图表）
 */
export function useECharts(elRef: ElementRef, optionFactory: () => EChartsOption) {
  /** ECharts 实例。用 shallowRef 是因为它不需要深度响应式 */
  const chart = shallowRef<echarts.ECharts | null>(null)
  /** 容器尺寸监听器 */
  let observer: ResizeObserver | null = null

  /** 渲染/刷新图表 */
  function update(): void {
    if (!chart.value) return
    // notMerge = true：数据项变少时不会残留上一次的图形
    chart.value.setOption(optionFactory(), true)
  }

  onMounted(() => {
    // 模板 ref 在组件挂载时已经赋值（Vue 在 patch 阶段就写好了）
    const el = elRef.value
    if (!el) return

    chart.value = echarts.init(el, undefined, { renderer: 'canvas' })

    // ⚠️ 这里**故意不**自动渲染，等调用方拿到数据后调用 update()。
    //
    // 【为什么？踩坑记录】
    //   图表配置依赖异步接口返回的数据。如果在 mounted 里就 setOption，
    //   此时数据还没到，配置里会出现空数组（例如雷达图的 indicator 为空），
    //   ECharts 内部会因为「没有指标」直接抛错。
    //   更糟的是：**mounted 钩子里抛出的异常会中断后面注册的所有钩子**——
    //   连页面自己 onMounted 里「调接口拉数据」都不会执行，
    //   结果就是整屏全是 0，还很难定位。
    //
    //   所以约定：**先拿数据，再渲染**。调用方在数据到位后调 update() 即可。

    // 容器尺寸变化时自动调整图表（比监听 window.resize 更可靠）
    observer = new ResizeObserver(() => chart.value?.resize())
    observer.observe(el)
  })

  onBeforeUnmount(() => {
    // 必须手动释放，否则 ECharts 实例会一直持有 DOM 与事件监听
    observer?.disconnect()
    observer = null
    chart.value?.dispose()
    chart.value = null
  })

  return { chart, update }
}
