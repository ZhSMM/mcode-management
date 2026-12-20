<!--
  在架构中的位置：监控大屏页面（路由 /screen，菜单在 sys_menu 表里配置）。

  【本页做什么】
    一屏展示系统运行状态：核心指标、访问趋势、模块排行、请求方式分布、
    服务健康、实时告警、地区分布、最近操作日志。
    数据来自一个接口 GET /api/screen/overview（后端把整屏数据打包返回）。

  【想改 X 该动哪里】
    想加一个图表        → 在下面的 body 三栏里加一个 .panel，用 useECharts 初始化；
    想换数据来源        → src/api/screen.ts + src/types/api.ts 里的 ScreenOverview；
    想改配色            → src/utils/echarts.ts 的 SCREEN_COLORS + 本页 CSS 变量；
    想改刷新频率        → 本页 AUTO_REFRESH_SECONDS 常量；
    想改尺寸适配方式    → 本页 updateScale() 函数。

  【用到的 API / 关键概念】
    - ECharts 5/6：柱状图、折线图、饼图、仪表盘、雷达图（按需引入，见 src/utils/echarts.ts）；
    - Element Plus：el-card / el-statistic / el-progress / el-tag / el-table / el-switch /
      el-tooltip / el-badge / el-timeline / el-alert / el-dropdown / el-divider / el-collapse；
    - 定时器：setInterval 做自动刷新与时钟，要记得在 onBeforeUnmount 里 clearInterval；
    - 缩放适配：固定 1920×1080 画布 + CSS transform: scale()。
-->
<template>
  <!--
    外层固定铺满视口（position: fixed），把后台框架的侧边栏/顶栏盖住，
    实现「进入大屏」的全屏效果；退出用右上角的「返回后台」按钮。
  -->
  <div class="screen-root">
    <div class="screen-canvas" :style="canvasStyle">
      <!-- ================= 顶部标题栏 ================= -->
      <header class="screen-header">
        <div class="screen-header__side screen-header__side--left">
          <el-tag type="success" effect="dark" round>系统运行正常</el-tag>
          <span class="screen-header__text">在线用户 {{ data.totals.onlineUsers }}</span>
        </div>

        <h1 class="screen-header__title">
          <span class="screen-header__title-cn">MCode 实时监控大屏</span>
          <span class="screen-header__title-en">REALTIME OPERATION MONITOR</span>
        </h1>

        <div class="screen-header__side screen-header__side--right">
          <span class="screen-header__clock">{{ clock }}</span>
          <span class="screen-header__text">更新于 {{ data.updatedAt || '--' }}</span>

          <!-- el-switch：自动刷新开关 -->
          <el-switch
            v-model="autoRefresh"
            inline-prompt
            active-text="自动"
            inactive-text="手动"
            style="--el-switch-on-color: #22d3ee"
            @change="handleAutoRefreshChange"
          />

          <el-tooltip content="全屏显示 / 退出全屏" placement="bottom">
            <el-button circle size="small" @click="toggleFullscreen">
              <el-icon><FullScreen /></el-icon>
            </el-button>
          </el-tooltip>

          <!-- el-dropdown：更多操作 -->
          <el-dropdown @command="handleCommand">
            <el-button circle size="small">
              <el-icon><MoreFilled /></el-icon>
            </el-button>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="refresh">立即刷新</el-dropdown-item>
                <el-dropdown-item command="components">查看组件清单</el-dropdown-item>
                <el-dropdown-item command="back" divided>返回后台</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </header>

      <!-- ================= 主体三栏 ================= -->
      <section class="screen-body">
        <!-- ---------- 左栏 ---------- -->
        <div class="screen-col">
          <!-- 核心指标：6 张卡片（el-card + el-statistic + el-progress） -->
          <div class="panel panel--metric">
            <div class="panel__header">
              <span class="panel__title">核心指标</span>
              <el-badge :value="6" type="info" />
            </div>
            <div class="metric-grid">
              <el-card v-for="item in metricCards" :key="item.label" shadow="never" class="metric-card">
                <div class="metric-card__label">
                  <el-icon :style="{ color: item.color }"><component :is="item.icon" /></el-icon>
                  <span>{{ item.label }}</span>
                </div>
                <el-statistic :value="item.value" :precision="item.precision ?? 0">
                  <template #suffix>
                    <span class="metric-card__suffix">{{ item.suffix }}</span>
                  </template>
                </el-statistic>
                <!-- el-progress：细条进度 -->
                <el-progress
                  :percentage="item.percentage"
                  :stroke-width="4"
                  :show-text="false"
                  :color="item.color"
                />
              </el-card>
            </div>
          </div>

          <!-- 模块排行：横向柱状图 -->
          <div class="panel panel--chart">
            <div class="panel__header">
              <span class="panel__title">模块访问 TOP</span>
              <el-tag size="small" type="info" effect="plain">真实数据</el-tag>
            </div>
            <div ref="ranking" class="chart chart--ranking"></div>
          </div>

          <!-- 请求方式分布：玫瑰图 -->
          <div class="panel panel--chart">
            <div class="panel__header">
              <span class="panel__title">请求方式分布</span>
              <el-tag size="small" type="info" effect="plain">真实数据</el-tag>
            </div>
            <div ref="distribution" class="chart chart--pie"></div>
          </div>
        </div>

        <!-- ---------- 中栏 ---------- -->
        <div class="screen-col">
          <!-- 访问趋势：面积折线 + 错误柱状（双 Y 轴） -->
          <div class="panel panel--chart panel--trend">
            <div class="panel__header">
              <span class="panel__title">近 12 小时访问趋势</span>
              <el-tag size="small" type="warning" effect="plain">模拟数据</el-tag>
            </div>
            <div ref="trend" class="chart chart--trend"></div>
          </div>

          <!-- 四个仪表盘：ECharts gauge -->
          <div class="panel panel--gauge">
            <div class="panel__header">
              <span class="panel__title">实时资源占用</span>
            </div>
            <div class="gauge-row">
              <div v-for="gauge in gauges" :key="gauge.title" class="gauge-item">
                <!-- 函数式 ref：把容器 DOM 按名字存起来（v-for 里静态 ref 不可靠） -->
                <div :ref="(el) => setGaugeRef(el, gauge.title)" class="chart chart--gauge"></div>
                <span class="gauge-item__label">{{ gauge.name }}</span>
              </div>
            </div>
          </div>

          <!-- 地区雷达 + 组件清单 -->
          <div class="screen-col screen-col--row">
            <div class="panel panel--chart panel--radar">
              <div class="panel__header">
                <span class="panel__title">地区访问分布</span>
                <el-tag size="small" type="warning" effect="plain">模拟数据</el-tag>
              </div>
              <div ref="radar" class="chart chart--radar"></div>
            </div>

            <!-- el-collapse：把「本页用到的组件」列出来，方便对照学习 -->
            <div class="panel panel--components">
              <div class="panel__header">
                <span class="panel__title">本页用到的组件</span>
                <el-tag size="small" type="success" effect="plain">组件练习</el-tag>
              </div>
              <el-collapse v-model="activePanel" class="component-collapse">
                <el-collapse-item title="Element Plus 组件" name="ep">
                  <div class="tag-cloud">
                    <el-tag v-for="tag in epComponents" :key="tag" size="small" effect="plain">
                      {{ tag }}
                    </el-tag>
                  </div>
                </el-collapse-item>
                <el-collapse-item title="ECharts 图表类型" name="echarts">
                  <div class="tag-cloud">
                    <el-tag
                      v-for="tag in echartsComponents"
                      :key="tag"
                      size="small"
                      type="success"
                      effect="plain"
                    >
                      {{ tag }}
                    </el-tag>
                  </div>
                </el-collapse-item>
                <el-collapse-item title="Vue / 原生能力" name="vue">
                  <div class="tag-cloud">
                    <el-tag
                      v-for="tag in vueComponents"
                      :key="tag"
                      size="small"
                      type="warning"
                      effect="plain"
                    >
                      {{ tag }}
                    </el-tag>
                  </div>
                </el-collapse-item>
              </el-collapse>
            </div>
          </div>
        </div>

        <!-- ---------- 右栏 ---------- -->
        <div class="screen-col">
          <!-- 实时告警：CSS 纵向滚动 + el-tag 分级 -->
          <div class="panel panel--alert">
            <div class="panel__header">
              <span class="panel__title">实时告警</span>
              <el-badge :value="data.alerts.length" type="danger" />
            </div>
            <div class="alert-list">
              <div class="alert-list__inner">
                <div v-for="alert in data.alerts" :key="alert.id" class="alert-item">
                  <el-tag :type="alertTagType(alert.level)" size="small" effect="dark" round>
                    {{ alertLabel(alert.level) }}
                  </el-tag>
                  <div class="alert-item__body">
                    <span class="alert-item__title">{{ alert.title }}</span>
                    <span class="alert-item__meta">{{ alert.source }} · {{ alert.time }}</span>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- 服务健康：el-table + el-tag + el-progress -->
          <div class="panel panel--service">
            <div class="panel__header">
              <span class="panel__title">服务健康状态</span>
              <el-tag size="small" type="warning" effect="plain">模拟数据</el-tag>
            </div>
            <el-table :data="data.services" size="small" class="service-table">
              <el-table-column prop="name" label="服务" min-width="90" />
              <el-table-column label="状态" width="70">
                <template #default="{ row }">
                  <el-tag :type="serviceTagType(row.status)" size="small" effect="dark">
                    {{ serviceLabel(row.status) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column prop="qps" label="QPS" width="70" align="right" />
              <el-table-column label="响应" width="80" align="right">
                <template #default="{ row }">{{ row.responseMs }}ms</template>
              </el-table-column>
              <el-table-column label="可用率" min-width="120">
                <template #default="{ row }">
                  <el-progress
                    :percentage="Math.round(row.uptime)"
                    :stroke-width="12"
                    :color="serviceColor(row.status)"
                    :format="formatPercent"
                  />
                </template>
              </el-table-column>
            </el-table>
          </div>

          <!-- el-alert + el-descriptions：系统信息 -->
          <div class="panel panel--info">
            <div class="panel__header">
              <span class="panel__title">运行环境</span>
            </div>
            <el-alert
              type="info"
              :closable="false"
              show-icon
              title="大屏数据分为「真实统计」与「模拟指标」两类，页面上已用标签区分。"
            />
            <el-descriptions :column="2" size="small" border class="info-descriptions">
              <el-descriptions-item label="运行时长">
                {{ Math.floor(data.totals.uptimeHours / 24) }} 天 {{ data.totals.uptimeHours % 24 }} 小时
              </el-descriptions-item>
              <el-descriptions-item label="错误率">{{ data.totals.errorRate }}%</el-descriptions-item>
              <el-descriptions-item label="平均耗时">{{ data.totals.avgResponseMs }} ms</el-descriptions-item>
              <el-descriptions-item label="请求总数">{{ data.totals.totalRequests }}</el-descriptions-item>
            </el-descriptions>
          </div>
        </div>
      </section>

      <!-- ================= 底部：操作日志 + 滚动条 ================= -->
      <footer class="screen-footer">
        <div class="screen-footer__main">
          <div class="panel__header panel__header--inline">
            <span class="panel__title">最近操作日志</span>
            <el-tag size="small" type="success" effect="plain">真实数据（analytics 数据源）</el-tag>
          </div>
          <el-table :data="data.logs.slice(0, 6)" size="small" height="120" class="log-table">
            <el-table-column prop="createdAt" label="时间" width="150" />
            <el-table-column prop="username" label="操作人" width="100" />
            <el-table-column prop="module" label="模块" width="110" />
            <el-table-column prop="action" label="动作" width="90" />
            <el-table-column prop="path" label="请求路径" min-width="200" show-overflow-tooltip />
            <el-table-column label="结果" width="80">
              <template #default="{ row }">
                <el-tag :type="row.success === 1 ? 'success' : 'danger'" size="small" effect="plain">
                  {{ row.success === 1 ? '成功' : '失败' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column label="耗时" width="90" align="right">
              <template #default="{ row }">{{ row.durationMs }} ms</template>
            </el-table-column>
          </el-table>
        </div>

        <!-- 经典大屏元素：横向滚动的跑马灯 -->
        <div class="ticker">
          <div class="ticker__label">最新动态</div>
          <div class="ticker__viewport">
            <div class="ticker__track">
              <span v-for="(log, index) in tickerItems" :key="`${log.id}-${index}`" class="ticker__item">
                [{{ log.time }}] {{ log.username }} 在 {{ log.module }} 执行了「{{ log.action }}」
              </span>
              <!-- 复制一份用于无缝衔接 -->
              <span v-for="(log, index) in tickerItems" :key="`dup-${log.id}-${index}`" class="ticker__item">
                [{{ log.time }}] {{ log.username }} 在 {{ log.module }} 执行了「{{ log.action }}」
              </span>
            </div>
          </div>
        </div>
      </footer>
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：监控大屏的业务页面。
 *
 * 初学者先看这里（本页的 5 个关键点）：
 *   1. **画布缩放**：大屏按 1920×1080 设计，再整体 scale 到当前屏幕。
 *      这样不管屏幕多大，布局比例都不会变形。
 *   2. **一个接口拿全屏数据**：`/api/screen/overview`，不是每个图表调一个接口。
 *   3. **ECharts 生命周期**：用 `useECharts()` 封装 init / resize / dispose 三件事。
 *   4. **定时器要清理**：`setInterval` 必须在 `onBeforeUnmount` 里 `clearInterval`，
 *      否则页面切走后定时器还在跑（内存泄漏 + 看不见的 CPU 占用）。
 *   5. **表格插槽**：`#default="{ row }"` 是 Element Plus 的作用域插槽，
 *      用来在单元格里放组件（这里放 el-tag / el-progress）。
 */
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { FullScreen, MoreFilled } from '@element-plus/icons-vue'
import type { EChartsOption, TooltipComponentOption } from 'echarts'
import type { EChartsType } from 'echarts/core'
import type { ComponentPublicInstance } from 'vue'

import { getScreenOverview } from '@/api/screen'
import { SCREEN_COLORS, initChart, useECharts } from '@/utils/echarts'
import type { ScreenAlert, ScreenOverview, ScreenService } from '@/types/api'

/* ------------------------------------------------------------------ */
/* 常量                                                                */
/* ------------------------------------------------------------------ */

/** 设计稿尺寸：所有布局按这个尺寸写，再整体缩放 */
const DESIGN_WIDTH = 1920
const DESIGN_HEIGHT = 1080

/** 自动刷新间隔（毫秒） */
const AUTO_REFRESH_SECONDS = 10

/* ------------------------------------------------------------------ */
/* 状态                                                                */
/* ------------------------------------------------------------------ */

const router = useRouter()

/** 大屏数据（初始为空，接口返回后填充） */
const data = ref<ScreenOverview>({
  updatedAt: '',
  totals: {
    onlineUsers: 0,
    totalRequests: 0,
    errorRate: 0,
    avgResponseMs: 0,
    cpuUsage: 0,
    memoryUsage: 0,
    uptimeHours: 0
  },
  trend: { labels: [], visits: [], errors: [] },
  ranking: { names: [], values: [] },
  distribution: { names: [], values: [] },
  regions: [],
  alerts: [],
  services: [],
  logs: []
})

/** 是否自动刷新 */
const autoRefresh = ref(true)

/** 顶部时钟 */
const clock = ref('')

/** 画布缩放比例 */
const scale = ref(1)

/** 组件清单折叠面板当前展开项 */
const activePanel = ref('ep')

/** 自动刷新定时器句柄 */
let refreshTimer: number | null = null

/** 时钟定时器句柄 */
let clockTimer: number | null = null

/* ------------------------------------------------------------------ */
/* 缩放适配                                                            */
/* ------------------------------------------------------------------ */

/**
 * 计算缩放比例：让 1920×1080 的画布完整放进当前窗口。
 *
 * 做什么：`min(窗口宽/1920, 窗口高/1080)`，再套一个 CSS transform。
 * 为什么用 transform 而不是响应式布局：响应式要写几十条媒体查询，
 *   而大屏的核心诉求是「等比缩放，布局永远不变形」，transform 一行就搞定。
 */
function updateScale(): void {
  scale.value = Math.min(window.innerWidth / DESIGN_WIDTH, window.innerHeight / DESIGN_HEIGHT)
}

/** 画布样式：把缩放比例绑定到 transform 上 */
const canvasStyle = computed(() => ({
  width: `${DESIGN_WIDTH}px`,
  height: `${DESIGN_HEIGHT}px`,
  transform: `scale(${scale.value})`
}))

/* ------------------------------------------------------------------ */
/* 图表配置                                                            */
/* ------------------------------------------------------------------ */

/**
 * 深色主题下所有图表共用的基础配置。
 *
 * 为什么单独抽出来：大屏要求全屏配色统一，色板散落在各处很容易出现
 * 「这个蓝和那个蓝差了一点」。统一在这里改一次即可。
 */
const baseOption: EChartsOption = {
  backgroundColor: 'transparent',
  textStyle: { color: '#c8d6e5' }
}

/** 共用的 tooltip 样式（深色半透明卡片） */
const baseTooltip: TooltipComponentOption = {
  backgroundColor: 'rgba(8, 20, 40, 0.92)',
  borderColor: 'rgba(34, 211, 238, 0.4)',
  textStyle: { color: '#e6f0ff' }
}

/**
 * 模块排行：横向柱状图。
 *
 * 【为什么用 `useTemplateRef` 而不是 `ref="xxx"` + `const xxx = ref()`？】
 *   Vue 3.5 提供了 `useTemplateRef('名字')`，它和模板里的 `ref="名字"` 一一对应，
 *   类型更准（`Readonly<ShallowRef<HTMLDivElement | null>>`），而且元素一定存在。
 *   更重要的是：`useTemplateRef` 返回的引用会**传给 useECharts**，
 *   这就让「容器引用」在脚本里被真正使用，vue-tsc 的 noUnusedLocals 不会报警。
 *   （踩坑记录：直接写 `ref="chartRef"` + `const chartRef = ref()`，
 *     如果这个变量只在模板里出现、脚本里从没读过，vue-tsc 会报
 *     TS6133「已声明但从未读取」——因为模板 ref 对它来说是「只写不读」。）
 */
const rankingEl = useTemplateRef<HTMLDivElement>('ranking')
const rankingChart = useECharts(rankingEl, (): EChartsOption => {
  const names = [...data.value.ranking.names].reverse()
  const values = [...data.value.ranking.values].reverse()
  return {
    ...baseOption,
    grid: { left: 8, right: 32, top: 10, bottom: 4, containLabel: true },
    xAxis: {
      type: 'value',
      splitLine: { lineStyle: { color: 'rgba(120,160,220,0.12)' } },
      axisLabel: { color: '#7d93b3' }
    },
    yAxis: {
      type: 'category',
      data: names,
      axisLine: { show: false },
      axisTick: { show: false },
      axisLabel: { color: '#9fb3cc', fontSize: 11 }
    },
    series: [
      {
        type: 'bar',
        data: values,
        barWidth: 10,
        itemStyle: {
          borderRadius: [0, 5, 5, 0],
          color: {
            type: 'linear',
            x: 0,
            y: 0,
            x2: 1,
            y2: 0,
            colorStops: [
              { offset: 0, color: '#22d3ee' },
              { offset: 1, color: '#3b82f6' }
            ]
          }
        },
        label: { show: true, position: 'right', color: '#7dd3fc', fontSize: 11 }
      }
    ]
  }
})
/** 刷新排行图 */
const updateRanking = rankingChart.update

/** 请求方式分布：玫瑰图 */
const distributionEl = useTemplateRef<HTMLDivElement>('distribution')
const distributionChart = useECharts(distributionEl, (): EChartsOption => {
  return {
    ...baseOption,
    tooltip: { ...baseTooltip, trigger: 'item' },
    legend: {
      bottom: 0,
      textStyle: { color: '#8fa6c4', fontSize: 11 },
      itemWidth: 8,
      itemHeight: 8
    },
    series: [
      {
        type: 'pie',
        radius: ['38%', '68%'],
        center: ['50%', '44%'],
        roseType: 'radius',
        avoidLabelOverlap: true,
        itemStyle: { borderColor: '#081226', borderWidth: 2 },
        label: { show: false },
        data: data.value.distribution.names.map((name, index) => ({
          name,
          value: data.value.distribution.values[index],
          itemStyle: { color: SCREEN_COLORS[index % SCREEN_COLORS.length] }
        }))
      }
    ]
  }
})
/** 刷新分布图 */
const updateDistribution = distributionChart.update

/** 访问趋势：面积折线 + 错误柱状（双 Y 轴） */
const trendEl = useTemplateRef<HTMLDivElement>('trend')
const trendChart = useECharts(trendEl, (): EChartsOption => {
  return {
    ...baseOption,
    tooltip: { ...baseTooltip, trigger: 'axis' },
    legend: {
      top: 0,
      right: 8,
      textStyle: { color: '#8fa6c4', fontSize: 11 },
      itemWidth: 10,
      itemHeight: 8
    },
    grid: { left: 8, right: 8, top: 30, bottom: 4, containLabel: true },
    xAxis: {
      type: 'category',
      data: data.value.trend.labels,
      axisLine: { lineStyle: { color: 'rgba(120,160,220,0.25)' } },
      axisLabel: { color: '#7d93b3', fontSize: 11 }
    },
    yAxis: [
      {
        type: 'value',
        // 注意：这里**不写 name**。图例（右上角）已经说明了哪条线是访问量，
        //   再写轴名会和图例文字叠在一起（实测过，很难看）。
        splitLine: { lineStyle: { color: 'rgba(120,160,220,0.1)' } },
        axisLabel: { color: '#7d93b3' }
      },
      {
        type: 'value',
        splitLine: { show: false },
        axisLabel: { color: '#7d93b3' }
      }
    ],
    series: [
      {
        name: '访问量',
        type: 'line',
        smooth: true,
        showSymbol: false,
        data: data.value.trend.visits,
        lineStyle: { width: 2, color: '#22d3ee' },
        itemStyle: { color: '#22d3ee' },
        areaStyle: {
          color: {
            type: 'linear',
            x: 0,
            y: 0,
            x2: 0,
            y2: 1,
            colorStops: [
              { offset: 0, color: 'rgba(34,211,238,0.45)' },
              { offset: 1, color: 'rgba(34,211,238,0.02)' }
            ]
          }
        }
      },
      {
        name: '错误数',
        type: 'bar',
        yAxisIndex: 1,
        barWidth: 8,
        data: data.value.trend.errors,
        itemStyle: { color: 'rgba(244,114,182,0.65)', borderRadius: [3, 3, 0, 0] }
      }
    ]
  }
})
/** 刷新趋势图 */
const updateTrend = trendChart.update

/** 地区分布：雷达图 */
const radarEl = useTemplateRef<HTMLDivElement>('radar')
const radarChart = useECharts(radarEl, (): EChartsOption => {
  // 【空数据兜底】雷达图没有 indicator 时 ECharts 内部会直接抛错，
  //   所以数据还没到时也要给一个占位指标，保证任何时候都能安全渲染。
  const regions =
    data.value.regions.length > 0
      ? data.value.regions
      : [{ name: '暂无数据', value: 0, rate: 0 }]

  return {
    ...baseOption,
    tooltip: { ...baseTooltip, trigger: 'item' },
    radar: {
      center: ['50%', '52%'],
      radius: '66%',
      indicator: regions.map((region) => ({ name: region.name, max: 1000 })),
      axisName: { color: '#9fb3cc', fontSize: 11 },
      splitLine: { lineStyle: { color: 'rgba(120,160,220,0.18)' } },
      splitArea: { areaStyle: { color: ['rgba(34,211,238,0.03)', 'rgba(34,211,238,0.07)'] } },
      axisLine: { lineStyle: { color: 'rgba(120,160,220,0.18)' } }
    },
    series: [
      {
        type: 'radar',
        symbol: 'circle',
        symbolSize: 4,
        data: [
          {
            value: regions.map((region) => region.value),
            name: '访问量',
            itemStyle: { color: '#22d3ee' },
            areaStyle: { color: 'rgba(34,211,238,0.28)' },
            lineStyle: { color: '#22d3ee' }
          }
        ]
      }
    ]
  }
})
/** 刷新雷达图 */
const updateRadar = radarChart.update

/**
 * 四个仪表盘（gauge）。
 *
 * 为什么用 `v-for` + 函数式 ref？
 *   Vue 3 里 `ref="xxx"` 写在 `v-for` 中会得到一个**数组**，顺序还不保证，
 *   和「哪个容器对应哪个指标」对不上。所以这里用**函数式 ref**
 *   （`:ref="(el) => setGaugeRef(el, name)"`），把 DOM 元素按指标名精确绑定。
 */
const gaugeRefs = ref<Record<string, HTMLDivElement | null>>({})

/**
 * 函数式 ref：把 DOM 元素按名字存起来。
 *
 * 注意参数类型：Vue 的函数式 ref 可能传入 `ComponentPublicInstance`（组件实例）
 *   或 `null`，所以先做 `instanceof HTMLDivElement` 判断再使用。
 */
function setGaugeRef(el: Element | ComponentPublicInstance | null, name: string): void {
  if (el instanceof HTMLDivElement) {
    gaugeRefs.value[name] = el
  }
}

/** 需要展示的仪表盘清单 */
const gauges = computed(() => [
  { name: 'CPU 占用', title: 'cpu' },
  { name: '内存占用', title: 'memory' },
  { name: '实时 QPS', title: 'qps' },
  { name: '在线用户', title: 'online' }
])

/** gauge 实例集合：指标名 → ECharts 实例 */
const gaugeInstances = new Map<string, EChartsType>()

/** 创建/更新一个仪表盘 */
function renderGauge(name: string): void {
  const el = gaugeRefs.value[name]
  if (!el) return

  let instance = gaugeInstances.get(name)
  if (!instance) {
    instance = initChart(el)
    gaugeInstances.set(name, instance)
  }

  const totals = data.value.totals
  const settings: Record<string, { value: number; max: number; color: string; unit: string }> = {
    cpu: { value: totals.cpuUsage, max: 100, color: '#22d3ee', unit: '%' },
    memory: { value: totals.memoryUsage, max: 100, color: '#38bdf8', unit: '%' },
    qps: { value: Math.min(999, Math.round(totals.totalRequests / 120)), max: 999, color: '#818cf8', unit: '' },
    online: { value: totals.onlineUsers, max: 100, color: '#34d399', unit: ' 人' }
  }
  const setting = settings[name]
  if (!setting) return

  instance.setOption(
    {
      series: [
        {
          type: 'gauge',
          startAngle: 210,
          endAngle: -30,
          min: 0,
          max: setting.max,
          radius: '96%',
          center: ['50%', '58%'],
          progress: { show: true, width: 8, itemStyle: { color: setting.color } },
          axisLine: { lineStyle: { width: 8, color: [[1, 'rgba(120,160,220,0.18)']] } },
          pointer: { show: false },
          axisTick: { show: false },
          splitLine: { show: false },
          axisLabel: { show: false },
          anchor: { show: false },
          title: { show: false },
          detail: {
            offsetCenter: [0, '18%'],
            fontSize: 18,
            fontWeight: 600,
            color: setting.color,
            formatter: (value: number) => `${value}${setting.unit}`
          },
          data: [{ value: setting.value }]
        }
      ]
    },
    true
  )
}

/* ------------------------------------------------------------------ */
/* 派生数据                                                            */
/* ------------------------------------------------------------------ */

/** 顶部 6 张指标卡 */
const metricCards = computed(() => {
  const totals = data.value.totals
  return [
    {
      label: '在线用户',
      value: totals.onlineUsers,
      suffix: '人',
      percentage: Math.min(100, totals.onlineUsers),
      color: '#22d3ee',
      icon: 'User'
    },
    {
      label: '请求总数',
      value: totals.totalRequests,
      suffix: '次',
      percentage: Math.min(100, totals.totalRequests),
      color: '#38bdf8',
      icon: 'Connection'
    },
    {
      label: '错误率',
      value: totals.errorRate,
      precision: 1,
      suffix: '%',
      percentage: Math.min(100, totals.errorRate * 10),
      color: totals.errorRate > 5 ? '#f43f5e' : '#34d399',
      icon: 'Warning'
    },
    {
      label: '平均耗时',
      value: totals.avgResponseMs,
      suffix: 'ms',
      percentage: Math.min(100, totals.avgResponseMs),
      color: '#818cf8',
      icon: 'Timer'
    },
    {
      label: 'CPU 占用',
      value: totals.cpuUsage,
      precision: 1,
      suffix: '%',
      percentage: Math.min(100, totals.cpuUsage),
      color: '#fbbf24',
      icon: 'Cpu'
    },
    {
      label: '内存占用',
      value: totals.memoryUsage,
      precision: 1,
      suffix: '%',
      percentage: Math.min(100, totals.memoryUsage),
      color: '#f472b6',
      icon: 'Coin'
    }
  ]
})

/** 跑马灯内容 */
const tickerItems = computed(() =>
  data.value.logs.slice(0, 8).map((log) => ({
    id: log.id,
    time: log.createdAt?.slice(11, 19) ?? '',
    username: log.username ?? '匿名',
    module: log.module ?? '系统',
    action: log.action ?? '访问'
  }))
)

/** 组件清单（本页用到的 Element Plus 组件） */
const epComponents = [
  'el-card',
  'el-statistic',
  'el-progress',
  'el-tag',
  'el-table',
  'el-switch',
  'el-tooltip',
  'el-badge',
  'el-alert',
  'el-descriptions',
  'el-collapse',
  'el-dropdown',
  'el-icon'
]

/** 组件清单（本页用到的 ECharts 图表） */
const echartsComponents = ['bar 柱状图', 'line 折线图', 'pie 玫瑰图', 'gauge 仪表盘', 'radar 雷达图']

/** 组件清单（本页用到的 Vue / 原生能力） */
const vueComponents = [
  'Composition API',
  'computed 计算属性',
  'setInterval 定时器',
  'CSS transform 缩放',
  'CSS 关键帧动画',
  'ResizeObserver',
  '作用域插槽 #default'
]

/* ------------------------------------------------------------------ */
/* 方法                                                                */
/* ------------------------------------------------------------------ */

/** 告警级别 → 标签类型 */
function alertTagType(level: ScreenAlert['level']): 'danger' | 'warning' | 'info' {
  if (level === 'critical') return 'danger'
  if (level === 'warning') return 'warning'
  return 'info'
}

/** 告警级别 → 中文 */
function alertLabel(level: ScreenAlert['level']): string {
  if (level === 'critical') return '严重'
  if (level === 'warning') return '警告'
  return '提示'
}

/** 服务状态 → 标签类型 */
function serviceTagType(status: ScreenService['status']): 'success' | 'warning' | 'danger' {
  if (status === 'up') return 'success'
  if (status === 'warn') return 'warning'
  return 'danger'
}

/** 服务状态 → 中文 */
function serviceLabel(status: ScreenService['status']): string {
  if (status === 'up') return '正常'
  if (status === 'warn') return '预警'
  return '故障'
}

/** 服务状态 → 进度条颜色 */
function serviceColor(status: ScreenService['status']): string {
  if (status === 'up') return '#34d399'
  if (status === 'warn') return '#fbbf24'
  return '#f43f5e'
}

/**
 * el-progress 的百分比文案格式化。
 *
 * 做什么：把数字后面加上 `%`。
 * 为什么单独抽成函数：el-progress 的 `format` 属性接收 `(percentage: number) => string`，
 *   在模板里直接写箭头函数虽然也能用，但类型标注在模板里容易让 vue-tsc 报错，
 *   抽到脚本里更清晰、也更好复用。
 */
function formatPercent(percentage: number): string {
  return `${percentage}%`
}

/**
 * 安全地渲染一个图表。
 *
 * 做什么：执行渲染动作，出错时只记录日志，不影响其它图表。
 * 为什么：大屏有 8 个图表，只要其中一个配置有问题，
 *   如果不隔离，整个 loadData 的 try/catch 会中断，**后面所有图表都刷不出来**。
 *   看板类页面要做的是「局部降级」——一个图表挂了，其余照常显示。
 */
function safeRender(name: string, render: () => void): void {
  try {
    render()
  } catch (error) {
    console.error(`[监控大屏] 图表「${name}」渲染失败：`, error)
  }
}

/**
 * 加载大屏数据。
 *
 * 做什么：调接口拿数据 → 填充 state → 通知所有图表重新渲染。
 * 为什么图表要手动 update()：ECharts 实例不是响应式的，
 *   数据变了必须自己调 setOption，Vue 不会帮你做。
 */
async function loadData(): Promise<void> {
  try {
    const result = await getScreenOverview()
    data.value = result

    // 数据到位后刷新所有图表（逐个隔离错误）
    safeRender('模块排行', updateRanking)
    safeRender('请求方式分布', updateDistribution)
    safeRender('访问趋势', updateTrend)
    safeRender('地区分布', updateRadar)
    safeRender('CPU 仪表盘', () => renderGauge('cpu'))
    safeRender('内存仪表盘', () => renderGauge('memory'))
    safeRender('QPS 仪表盘', () => renderGauge('qps'))
    safeRender('在线用户仪表盘', () => renderGauge('online'))
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  }
}

/** 启动自动刷新 */
function startAutoRefresh(): void {
  stopAutoRefresh()
  refreshTimer = window.setInterval(loadData, AUTO_REFRESH_SECONDS * 1000)
}

/** 停止自动刷新（一定要 clearInterval，否则定时器会一直跑） */
function stopAutoRefresh(): void {
  if (refreshTimer !== null) {
    window.clearInterval(refreshTimer)
    refreshTimer = null
  }
}

/** 开关自动刷新 */
function handleAutoRefreshChange(value: string | number | boolean): void {
  if (value) {
    startAutoRefresh()
  } else {
    stopAutoRefresh()
  }
}

/** 更新顶部时钟 */
function updateClock(): void {
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  clock.value = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`
}

/** 切换全屏 */
function toggleFullscreen(): void {
  if (document.fullscreenElement) {
    document.exitFullscreen()
  } else {
    document.documentElement.requestFullscreen()
  }
}

/** 下拉菜单命令 */
function handleCommand(command: string): void {
  if (command === 'refresh') {
    loadData()
    ElMessage.success('已刷新')
  } else if (command === 'components') {
    activePanel.value = 'ep'
    ElMessage.info('右侧「本页用到的组件」列出了本页面练习的组件')
  } else if (command === 'back') {
    router.push('/dashboard')
  }
}

/* ------------------------------------------------------------------ */
/* 生命周期                                                            */
/* ------------------------------------------------------------------ */

onMounted(async () => {
  updateScale()
  updateClock()
  window.addEventListener('resize', updateScale)

  // 时钟每 1 秒更新一次
  clockTimer = window.setInterval(updateClock, 1000)

  // 先拉数据，再（如果开启）启动自动刷新
  await loadData()
  if (autoRefresh.value) {
    startAutoRefresh()
  }
})

onBeforeUnmount(() => {
  // 清理三样东西：事件监听、两个定时器、图表实例（图表由 useECharts 内部清理）
  window.removeEventListener('resize', updateScale)
  stopAutoRefresh()
  if (clockTimer !== null) {
    window.clearInterval(clockTimer)
    clockTimer = null
  }
  gaugeInstances.forEach((instance) => instance.dispose())
  gaugeInstances.clear()
})
</script>

<style scoped>
/* ------------------------------------------------------------------ */
/* 变量：整套大屏的颜色都从这里取，换主题只改这一处                        */
/* ------------------------------------------------------------------ */
.screen-root {
  --screen-bg: #050a18;
  --panel-bg: rgba(13, 27, 54, 0.72);
  --panel-border: rgba(56, 189, 248, 0.22);
  --panel-title: #7dd3fc;
  --text-primary: #d8e6f5;
  --text-secondary: #7d93b3;
  --accent: #22d3ee;

  position: fixed;
  inset: 0;
  z-index: 2000;
  overflow: hidden;
  background:
    radial-gradient(circle at 20% 10%, rgba(34, 211, 238, 0.12), transparent 45%),
    radial-gradient(circle at 80% 90%, rgba(129, 140, 248, 0.12), transparent 45%),
    var(--screen-bg);
}

/** 画布：固定 1920×1080，整体缩放并居中 */
.screen-canvas {
  position: absolute;
  left: 50%;
  top: 50%;
  transform-origin: center center;
  margin-left: -960px;
  margin-top: -540px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px;
}

/* ---------------- 顶部标题栏 ---------------- */
.screen-header {
  height: 64px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 18px;
  background: linear-gradient(90deg, rgba(9, 20, 44, 0.2), rgba(20, 52, 96, 0.75), rgba(9, 20, 44, 0.2));
  border-bottom: 1px solid var(--panel-border);
}

.screen-header__side {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 420px;
}

.screen-header__side--right {
  justify-content: flex-end;
}

.screen-header__title {
  margin: 0;
  text-align: center;
  line-height: 1.1;
}

.screen-header__title-cn {
  display: block;
  font-size: 26px;
  font-weight: 700;
  letter-spacing: 4px;
  color: #e8f6ff;
  text-shadow: 0 0 18px rgba(34, 211, 238, 0.55);
}

.screen-header__title-en {
  display: block;
  font-size: 10px;
  letter-spacing: 3px;
  color: rgba(125, 211, 252, 0.65);
}

.screen-header__clock {
  font-family: 'Consolas', 'Menlo', monospace;
  font-size: 16px;
  color: var(--accent);
}

.screen-header__text {
  font-size: 12px;
  color: var(--text-secondary);
}

/* ---------------- 主体 ---------------- */
.screen-body {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 460px 1fr 460px;
  gap: 12px;
}

.screen-col {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-height: 0;
}

/** 中栏下半部分：两个面板并排 */
.screen-col--row {
  flex-direction: row;
}

.screen-col--row > * {
  flex: 1;
  min-width: 0;
}

/* ---------------- 面板（卡片） ---------------- */
.panel {
  position: relative;
  background: var(--panel-bg);
  border: 1px solid var(--panel-border);
  border-radius: 6px;
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}

/** 面板四角装饰线（大屏经典元素，纯 CSS 实现） */
.panel::before,
.panel::after {
  content: '';
  position: absolute;
  width: 14px;
  height: 14px;
  border-color: var(--accent);
  opacity: 0.8;
}

.panel::before {
  left: -1px;
  top: -1px;
  border-left: 2px solid;
  border-top: 2px solid;
}

.panel::after {
  right: -1px;
  bottom: -1px;
  border-right: 2px solid;
  border-bottom: 2px solid;
}

.panel__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
  flex-shrink: 0;
}

.panel__header--inline {
  margin-bottom: 6px;
}

.panel__title {
  font-size: 14px;
  font-weight: 600;
  color: var(--panel-title);
  letter-spacing: 1px;
  padding-left: 8px;
  border-left: 3px solid var(--accent);
}

.panel--metric {
  flex-shrink: 0;
}

.panel--chart {
  flex: 1;
}

.panel--trend {
  flex: 1.35;
}

.panel--gauge {
  flex-shrink: 0;
  height: 210px;
}

.panel--radar,
.panel--components {
  flex: 1;
}

.panel--alert {
  flex: 1.15;
}

.panel--service {
  flex: 1.25;
}

.panel--info {
  flex-shrink: 0;
}

/* ---------------- 指标卡 ---------------- */
.metric-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}

.metric-card {
  border: 1px solid rgba(120, 160, 220, 0.14);
  background: rgba(10, 22, 44, 0.6);
  border-radius: 4px;
}

.metric-card :deep(.el-card__body) {
  padding: 10px 12px;
}

.metric-card__label {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  color: var(--text-secondary);
  margin-bottom: 4px;
}

.metric-card :deep(.el-statistic__content) {
  font-size: 22px;
  font-weight: 700;
  color: #e8f6ff;
}

.metric-card__suffix {
  font-size: 12px;
  color: var(--text-secondary);
  margin-left: 2px;
}

/* ---------------- 图表容器 ---------------- */
.chart {
  width: 100%;
  min-height: 0;
}

.chart--ranking {
  flex: 1;
}

.chart--pie {
  flex: 1;
}

.chart--trend {
  flex: 1;
}

.chart--radar {
  flex: 1;
}

.chart--gauge {
  width: 100%;
  height: 130px;
}

/* ---------------- 仪表盘 ---------------- */
.gauge-row {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
  flex: 1;
  min-height: 0;
}

.gauge-item {
  display: flex;
  flex-direction: column;
  align-items: center;
}

.gauge-item__label {
  font-size: 12px;
  color: var(--text-secondary);
  margin-top: -8px;
}

/* ---------------- 告警列表（纵向跑马灯） ---------------- */
.alert-list {
  flex: 1;
  min-height: 0;
  overflow: hidden;
  position: relative;
  /* 上下渐隐，让滚动看起来更自然 */
  mask-image: linear-gradient(180deg, transparent, #000 12%, #000 88%, transparent);
}

.alert-list__inner {
  animation: alertScroll 18s linear infinite;
}

@keyframes alertScroll {
  0% {
    transform: translateY(0);
  }
  100% {
    transform: translateY(-50%);
  }
}

.alert-item {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 7px 4px;
  border-bottom: 1px dashed rgba(120, 160, 220, 0.12);
}

.alert-item__body {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.alert-item__title {
  font-size: 12px;
  color: var(--text-primary);
}

.alert-item__meta {
  font-size: 11px;
  color: var(--text-secondary);
}

/* ---------------- 表格 ---------------- */
.service-table,
.log-table {
  --el-table-bg-color: transparent;
  --el-table-tr-bg-color: transparent;
  --el-table-row-hover-bg-color: rgba(34, 211, 238, 0.08);
  --el-table-border-color: rgba(120, 160, 220, 0.12);
  --el-table-text-color: var(--text-primary);
  --el-table-header-text-color: var(--text-secondary);
}

.info-descriptions {
  margin-top: 8px;
}

.info-descriptions :deep(.el-descriptions__cell) {
  border-color: rgba(120, 160, 220, 0.12);
}

.info-descriptions :deep(.el-descriptions__label) {
  color: var(--text-secondary);
}

/* ---------------- 组件清单 ---------------- */
.component-collapse {
  --el-collapse-header-bg-color: transparent;
  --el-collapse-content-bg-color: transparent;
  --el-collapse-border-color: rgba(120, 160, 220, 0.12);
  --el-collapse-header-text-color: var(--text-primary);
  --el-collapse-content-text-color: var(--text-secondary);
}

.component-collapse :deep(.el-collapse-item__header),
.component-collapse :deep(.el-collapse-item__wrap) {
  background: transparent;
}

.tag-cloud {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  padding: 4px 2px 8px;
}

/* ---------------- 底部 ---------------- */
.screen-footer {
  height: 176px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.screen-footer__main {
  flex: 1;
  min-height: 0;
  background: var(--panel-bg);
  border: 1px solid var(--panel-border);
  border-radius: 6px;
  padding: 8px 12px;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

/* 跑马灯 */
.ticker {
  height: 30px;
  display: flex;
  align-items: center;
  overflow: hidden;
  background: rgba(13, 27, 54, 0.72);
  border: 1px solid var(--panel-border);
  border-radius: 4px;
}

.ticker__label {
  flex-shrink: 0;
  padding: 0 12px;
  height: 100%;
  line-height: 28px;
  font-size: 12px;
  color: #04121f;
  background: var(--accent);
  font-weight: 600;
}

.ticker__viewport {
  flex: 1;
  overflow: hidden;
  white-space: nowrap;
}

.ticker__track {
  display: inline-block;
  animation: tickerScroll 40s linear infinite;
}

.ticker__item {
  font-size: 12px;
  color: var(--text-secondary);
  margin-right: 40px;
}

@keyframes tickerScroll {
  0% {
    transform: translateX(0);
  }
  100% {
    transform: translateX(-50%);
  }
}
</style>
