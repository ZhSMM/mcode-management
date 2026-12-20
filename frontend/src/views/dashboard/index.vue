<!--
  在架构中的位置：首页 / 仪表盘（动态路由：views/dashboard/index）。
  初学者先看这里：
    本页做什么：显示 6 个统计卡片（用户/角色/菜单/部门/字典/参数数量），
    以及最近的操作日志表格。数据全部来自一个接口 GET /api/dashboard/summary。
    关键字段说明：
      userCount / roleCount / menuCount / deptCount / dictCount / configCount —— 统计数字；
      recentOperationLogs —— 最近操作日志数组（来自 analytics 数据源）。
    想改 X 该动哪里：
      想加一张卡片 → 在 summaryCards 数组里加一项即可；
      想改接口 → src/api/dashboard.ts。
  用到的 API / 关键概念：
    - el-card / el-table / el-statistic：Element Plus 组件；
    - v-loading：Element Plus 的加载指令。
-->
<template>
  <PageContainer title="首页">
    <template #extra>
      <el-button :loading="loading" @click="loadSummary">
        <el-icon><Refresh /></el-icon>刷新
      </el-button>
    </template>

    <!-- 统计卡片 -->
    <el-row :gutter="16">
      <el-col v-for="card in summaryCards" :key="card.key" :xs="12" :sm="8" :md="4">
        <div class="stat-card">
          <div class="stat-card__icon" :style="{ backgroundColor: card.color }">
            <el-icon><component :is="card.icon" /></el-icon>
          </div>
          <div>
            <div class="stat-card__value">{{ card.value }}</div>
            <div class="stat-card__title">{{ card.title }}</div>
          </div>
        </div>
      </el-col>
    </el-row>

    <!-- 最近操作日志 -->
    <el-card class="mt-16" shadow="never">
      <template #header>
        <div class="card-header">
          <span>最近操作日志</span>
        </div>
      </template>

      <el-table v-loading="loading" :data="summary.recentOperationLogs ?? []" border stripe>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column prop="username" label="操作人" width="120" />
        <el-table-column prop="module" label="模块" width="140" />
        <el-table-column prop="action" label="动作" width="120" />
        <el-table-column prop="path" label="请求路径" min-width="200" show-overflow-tooltip />
        <el-table-column label="结果" width="90">
          <template #default="{ row }">
            <el-tag :type="row.success === 1 ? 'success' : 'danger'" size="small">
              {{ row.success === 1 ? '成功' : '失败' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="durationMs" label="耗时(ms)" width="100" />
        <el-table-column prop="createdAt" label="发生时间" width="180" />
      </el-table>
    </el-card>
  </PageContainer>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：首页组件。
 *
 * 初学者先看这里：
 *   统计数字不是前端数出来的，而是后端算好直接返回的 —— 这样首页只发 1 个请求。
 *   `summaryCards` 是一个 computed：根据接口返回的 summary 对象，
 *   组装成"标题 + 数值 + 图标 + 颜色"的可渲染数组，加卡片只要往数组里加一项。
 *
 * 用到的 API / 关键概念：
 *   - computed：根据响应式数据派生展示数据；
 *   - onMounted：组件挂载后自动加载数据（相当于 Vue2 的 mounted）。
 */
import { computed, onMounted, ref } from 'vue'
import { Refresh } from '@element-plus/icons-vue'
import PageContainer from '@/components/PageContainer.vue'
import { getDashboardSummary } from '@/api/dashboard'
import type { DashboardSummary } from '@/types/api'

/** 加载中状态 */
const loading = ref(false)

/** 汇总数据（初始为空对象，模板里用 ?? 兜底） */
const summary = ref<DashboardSummary>({
  userCount: 0,
  roleCount: 0,
  menuCount: 0,
  deptCount: 0,
  dictCount: 0,
  configCount: 0,
  recentOperationLogs: []
})

/** 统计卡片配置：想加卡片就往这里加一项 */
const summaryCards = computed(() => [
  { key: 'user', title: '用户数量', value: summary.value.userCount, icon: 'User', color: '#409eff' },
  { key: 'role', title: '角色数量', value: summary.value.roleCount, icon: 'Lock', color: '#67c23a' },
  { key: 'menu', title: '菜单数量', value: summary.value.menuCount, icon: 'Menu', color: '#e6a23c' },
  { key: 'dept', title: '部门数量', value: summary.value.deptCount, icon: 'OfficeBuilding', color: '#909399' },
  { key: 'dict', title: '字典数量', value: summary.value.dictCount, icon: 'Dictionary', color: '#f56c6c' },
  { key: 'config', title: '参数数量', value: summary.value.configCount, icon: 'Tools', color: '#8b5cf6' }
])

/**
 * 加载首页数据。
 * 做什么：调 GET /api/dashboard/summary，把结果放进 summary。
 * 为什么用 try/catch：接口失败时页面要保持"0"的骨架，而不是整页白屏。
 */
async function loadSummary(): Promise<void> {
  loading.value = true
  try {
    const data = await getDashboardSummary()
    summary.value = data
  } catch {
    // 错误提示已由 axios 拦截器统一弹出
  } finally {
    loading.value = false
  }
}

onMounted(loadSummary)
</script>

<style scoped>
.card-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-weight: 600;
}

.stat-card {
  margin-bottom: 16px;
}
</style>
