<!--
  在架构中的位置：参数配置页（动态路由：views/system/config/index）。
  初学者先看这里：
    本页做什么：最标准的"列表页 CRUD"，用来管理键值对形式的系统参数，
      例如 sys.index.title = MCode 管理框架（首页标题）。
    关键字段说明：
      configKey 参数名（唯一）；configValue 参数值；
      configName 参数显示名（给人看的）；remark 备注。
    想改 X 该动哪里：
      想改参数接口 → src/api/config.ts；
      想加一个字段 → types/api.ts 的 ConfigSaveRequest + 本页表单。
  用到的 API / 关键概念：
    - GET/POST/PUT/DELETE /api/configs；
    - 参数名唯一，新增重复时后端会返回 400，前端会自动弹出提示。
-->
<template>
  <PageContainer title="参数配置">
    <el-card shadow="never">
      <el-form :inline="true" class="search-form" @submit.prevent="handleSearch">
        <el-form-item label="关键字">
          <el-input
            v-model="query.keyword"
            placeholder="参数名 / 显示名"
            clearable
            class="w-200"
            @keyup.enter="handleSearch"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleSearch">查询</el-button>
          <el-button @click="handleReset">重置</el-button>
        </el-form-item>
      </el-form>

      <div class="toolbar">
        <el-button v-permission="'system:config:create'" type="primary" @click="openCreate">
          <el-icon><Plus /></el-icon>新增参数
        </el-button>
        <el-button :loading="loading" @click="loadData">刷新</el-button>
      </div>

      <el-table v-loading="loading" :data="list" border stripe>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column prop="configKey" label="参数名" min-width="200" />
        <el-table-column prop="configValue" label="参数值" min-width="180" show-overflow-tooltip />
        <el-table-column prop="configName" label="显示名" min-width="150" />
        <el-table-column prop="remark" label="备注" min-width="160" show-overflow-tooltip />
        <el-table-column label="操作" width="150" fixed="right">
          <template #default="{ row }">
            <el-button
              v-permission="'system:config:update'"
              link
              type="primary"
              size="small"
              @click="openEdit(row)"
            >
              编辑
            </el-button>
            <el-button
              v-permission="'system:config:delete'"
              link
              type="danger"
              size="small"
              @click="handleDelete(row)"
            >
              删除
            </el-button>
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-wrapper">
        <el-pagination
          v-model:current-page="query.page"
          v-model:page-size="query.pageSize"
          :total="total"
          :page-sizes="[10, 20, 50]"
          layout="total, sizes, prev, pager, next, jumper"
          @size-change="loadData"
          @current-change="loadData"
        />
      </div>
    </el-card>

    <el-dialog
      v-model="dialogVisible"
      :title="form.id === null ? '新增参数' : '编辑参数'"
      width="520px"
      destroy-on-close
      @closed="resetForm"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="90px">
        <el-form-item label="参数名" prop="configKey">
          <el-input v-model="form.configKey" placeholder="如 sys.index.title（唯一）" />
        </el-form-item>
        <el-form-item label="参数值" prop="configValue">
          <el-input v-model="form.configValue" placeholder="如 MCode 管理框架" />
        </el-form-item>
        <el-form-item label="显示名" prop="configName">
          <el-input v-model="form.configName" placeholder="如 首页标题" />
        </el-form-item>
        <el-form-item label="备注" prop="remark">
          <el-input v-model="form.remark" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="dialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="handleSubmit">确定</el-button>
        </div>
      </template>
    </el-dialog>
  </PageContainer>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：参数配置页组件。
 *
 * 初学者先看这里：
 *   这个页面是"标准列表页模板"，以后写别的业务页面可以直接照抄它的结构：
 *     搜索表单 → 工具栏 → 表格 → 分页 → 对话框表单 → 删除确认
 *
 * 用到的 API / 关键概念：
 *   - 列表接口返回 { list, total, page, pageSize }，直接取 list 和 total 渲染。
 */
import { onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus'
import { Plus } from '@element-plus/icons-vue'
import PageContainer from '@/components/PageContainer.vue'
import { createConfig, deleteConfig, getConfigs, updateConfig } from '@/api/config'
import type { SysConfig } from '@/types/api'

/** 参数表单数据 */
interface ConfigFormModel {
  id: number | null
  configKey: string
  configValue: string
  configName: string
  remark: string
}

const loading = ref(false)
const submitting = ref(false)
const list = ref<SysConfig[]>([])
const total = ref(0)

const query = reactive({
  page: 1,
  pageSize: 10,
  keyword: ''
})

async function loadData(): Promise<void> {
  loading.value = true
  try {
    const data = await getConfigs({
      page: query.page,
      pageSize: query.pageSize,
      keyword: query.keyword || undefined
    })
    list.value = data.list ?? []
    total.value = data.total ?? 0
  } catch {
    list.value = []
    total.value = 0
  } finally {
    loading.value = false
  }
}

function handleSearch(): void {
  query.page = 1
  loadData()
}

function handleReset(): void {
  query.page = 1
  query.pageSize = 10
  query.keyword = ''
  loadData()
}

/* ---------------- 新增 / 编辑 ---------------- */

const formRef = ref<FormInstance>()
const dialogVisible = ref(false)

function createEmptyForm(): ConfigFormModel {
  return { id: null, configKey: '', configValue: '', configName: '', remark: '' }
}

const form = reactive<ConfigFormModel>(createEmptyForm())

const rules: FormRules = {
  configKey: [{ required: true, message: '请输入参数名', trigger: 'blur' }],
  configValue: [{ required: true, message: '请输入参数值', trigger: 'blur' }]
}

function openCreate(): void {
  Object.assign(form, createEmptyForm())
  dialogVisible.value = true
}

function openEdit(row: SysConfig): void {
  Object.assign(form, {
    id: row.id,
    configKey: row.configKey,
    configValue: row.configValue,
    configName: row.configName,
    remark: row.remark
  })
  dialogVisible.value = true
}

function resetForm(): void {
  Object.assign(form, createEmptyForm())
  formRef.value?.clearValidate()
}

async function handleSubmit(): Promise<void> {
  if (!formRef.value) return
  const valid = await formRef.value.validate().catch(() => false)
  if (!valid) return

  submitting.value = true
  try {
    const payload = {
      configKey: form.configKey,
      configValue: form.configValue,
      configName: form.configName,
      remark: form.remark
    }
    if (form.id === null) {
      await createConfig(payload)
      ElMessage.success('新增成功')
    } else {
      await updateConfig(form.id, payload)
      ElMessage.success('修改成功')
    }
    dialogVisible.value = false
    loadData()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  } finally {
    submitting.value = false
  }
}

/* ---------------- 删除 ---------------- */

async function handleDelete(row: SysConfig): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定要删除参数「${row.configKey}」吗？`, '提示', {
      type: 'warning',
      confirmButtonText: '确定',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }

  try {
    await deleteConfig(row.id)
    ElMessage.success('删除成功')
    if (list.value.length === 1 && query.page > 1) {
      query.page -= 1
    }
    loadData()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  }
}

onMounted(loadData)
</script>
