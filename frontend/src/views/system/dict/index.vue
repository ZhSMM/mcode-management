<!--
  在架构中的位置：字典管理页（动态路由：views/system/dict/index）。
  初学者先看这里：
    本页做什么：两个 Tab，分别管理「字典类型」和「字典数据」。
      - 字典类型：如 sys_user_status（用户状态），是一组数据的"分类"；
      - 字典数据：该分类下的具体条目，如 1=正常、0=停用。
    关键字段说明：
      字典类型：dictName 名称、dictType 类型编码（唯一，业务代码用它取数据）、
                status 状态、remark 备注；
      字典数据：dictType 属于哪个类型、label 显示文本、value 存储值、
                sortOrder 排序号、status 状态、remark 备注。
    想改 X 该动哪里：
      想改字典接口 → src/api/dict.ts；
      想增删 Tab → 模板里的 el-tabs。
  用到的 API / 关键概念：
    - el-tabs / el-tab-pane：标签页；
    - GET /api/dict-types、GET /api/dict-items（用 dictType 过滤）。
-->
<template>
  <PageContainer title="字典管理">
    <el-card shadow="never">
      <el-tabs v-model="activeTab">
        <!-- ============ 字典类型 ============ -->
        <el-tab-pane label="字典类型" name="type">
          <el-form :inline="true" class="search-form" @submit.prevent="handleSearchType">
            <el-form-item label="关键字">
              <el-input
                v-model="typeQuery.keyword"
                placeholder="名称 / 类型编码"
                clearable
                class="w-200"
                @keyup.enter="handleSearchType"
              />
            </el-form-item>
            <el-form-item label="状态">
              <el-select v-model="typeQuery.status" placeholder="全部" clearable class="w-120">
                <el-option label="启用" :value="1" />
                <el-option label="停用" :value="0" />
              </el-select>
            </el-form-item>
            <el-form-item>
              <el-button type="primary" @click="handleSearchType">查询</el-button>
              <el-button @click="resetTypeQuery">重置</el-button>
            </el-form-item>
          </el-form>

          <div class="toolbar">
            <el-button v-permission="'system:dict:create'" type="primary" @click="openCreateType">
              <el-icon><Plus /></el-icon>新增类型
            </el-button>
            <el-button :loading="typeLoading" @click="loadTypes">刷新</el-button>
          </div>

          <el-table v-loading="typeLoading" :data="typeList" border stripe>
            <el-table-column prop="id" label="ID" width="70" />
            <el-table-column prop="dictName" label="字典名称" min-width="150" />
            <el-table-column prop="dictType" label="类型编码" min-width="170" />
            <el-table-column label="状态" width="90">
              <template #default="{ row }">
                <DictTag :value="row.status" />
              </template>
            </el-table-column>
            <el-table-column prop="remark" label="备注" min-width="180" show-overflow-tooltip />
            <el-table-column prop="createdAt" label="创建时间" width="180" />
            <el-table-column label="操作" width="150" fixed="right">
              <template #default="{ row }">
                <el-button
                  v-permission="'system:dict:update'"
                  link
                  type="primary"
                  size="small"
                  @click="openEditType(row)"
                >
                  编辑
                </el-button>
                <el-button
                  v-permission="'system:dict:delete'"
                  link
                  type="danger"
                  size="small"
                  @click="handleDeleteType(row)"
                >
                  删除
                </el-button>
              </template>
            </el-table-column>
          </el-table>

          <div class="pagination-wrapper">
            <el-pagination
              v-model:current-page="typeQuery.page"
              v-model:page-size="typeQuery.pageSize"
              :total="typeTotal"
              :page-sizes="[10, 20, 50]"
              layout="total, sizes, prev, pager, next, jumper"
              @size-change="loadTypes"
              @current-change="loadTypes"
            />
          </div>
        </el-tab-pane>

        <!-- ============ 字典数据 ============ -->
        <el-tab-pane label="字典数据" name="item">
          <el-form :inline="true" class="search-form" @submit.prevent="handleSearchItem">
            <el-form-item label="字典类型">
              <el-select v-model="itemQuery.dictType" placeholder="全部" clearable class="w-200">
                <el-option
                  v-for="option in typeOptions"
                  :key="option.id"
                  :label="`${option.dictName}（${option.dictType}）`"
                  :value="option.dictType"
                />
              </el-select>
            </el-form-item>
            <el-form-item label="关键字">
              <el-input
                v-model="itemQuery.keyword"
                placeholder="标签 / 值"
                clearable
                class="w-200"
                @keyup.enter="handleSearchItem"
              />
            </el-form-item>
            <el-form-item>
              <el-button type="primary" @click="handleSearchItem">查询</el-button>
              <el-button @click="resetItemQuery">重置</el-button>
            </el-form-item>
          </el-form>

          <div class="toolbar">
            <el-button v-permission="'system:dict:create'" type="primary" @click="openCreateItem">
              <el-icon><Plus /></el-icon>新增数据
            </el-button>
            <el-button :loading="itemLoading" @click="loadItems">刷新</el-button>
          </div>

          <el-table v-loading="itemLoading" :data="itemList" border stripe>
            <el-table-column prop="id" label="ID" width="70" />
            <el-table-column prop="dictType" label="字典类型" min-width="170" />
            <el-table-column prop="label" label="标签" min-width="140" />
            <el-table-column prop="value" label="值" min-width="140" />
            <el-table-column prop="sortOrder" label="排序" width="80" />
            <el-table-column label="状态" width="90">
              <template #default="{ row }">
                <DictTag :value="row.status" />
              </template>
            </el-table-column>
            <el-table-column prop="remark" label="备注" min-width="150" show-overflow-tooltip />
            <el-table-column label="操作" width="150" fixed="right">
              <template #default="{ row }">
                <el-button
                  v-permission="'system:dict:update'"
                  link
                  type="primary"
                  size="small"
                  @click="openEditItem(row)"
                >
                  编辑
                </el-button>
                <el-button
                  v-permission="'system:dict:delete'"
                  link
                  type="danger"
                  size="small"
                  @click="handleDeleteItem(row)"
                >
                  删除
                </el-button>
              </template>
            </el-table-column>
          </el-table>

          <div class="pagination-wrapper">
            <el-pagination
              v-model:current-page="itemQuery.page"
              v-model:page-size="itemQuery.pageSize"
              :total="itemTotal"
              :page-sizes="[10, 20, 50]"
              layout="total, sizes, prev, pager, next, jumper"
              @size-change="loadItems"
              @current-change="loadItems"
            />
          </div>
        </el-tab-pane>
      </el-tabs>
    </el-card>

    <!-- 字典类型 新增/编辑 -->
    <el-dialog
      v-model="typeDialogVisible"
      :title="typeForm.id === null ? '新增字典类型' : '编辑字典类型'"
      width="520px"
      destroy-on-close
      @closed="resetTypeForm"
    >
      <el-form ref="typeFormRef" :model="typeForm" :rules="typeRules" label-width="90px">
        <el-form-item label="字典名称" prop="dictName">
          <el-input v-model="typeForm.dictName" placeholder="如 用户状态" />
        </el-form-item>
        <el-form-item label="类型编码" prop="dictType">
          <el-input v-model="typeForm.dictType" placeholder="如 sys_user_status（唯一）" />
        </el-form-item>
        <el-form-item label="状态" prop="status">
          <el-radio-group v-model="typeForm.status">
            <el-radio :value="1">启用</el-radio>
            <el-radio :value="0">停用</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="备注" prop="remark">
          <el-input v-model="typeForm.remark" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="typeDialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="handleSubmitType">确定</el-button>
        </div>
      </template>
    </el-dialog>

    <!-- 字典数据 新增/编辑 -->
    <el-dialog
      v-model="itemDialogVisible"
      :title="itemForm.id === null ? '新增字典数据' : '编辑字典数据'"
      width="520px"
      destroy-on-close
      @closed="resetItemForm"
    >
      <el-form ref="itemFormRef" :model="itemForm" :rules="itemRules" label-width="90px">
        <el-form-item label="字典类型" prop="dictType">
          <el-select v-model="itemForm.dictType" placeholder="请选择字典类型" class="w-200">
            <el-option
              v-for="option in typeOptions"
              :key="option.id"
              :label="`${option.dictName}（${option.dictType}）`"
              :value="option.dictType"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="标签" prop="label">
          <el-input v-model="itemForm.label" placeholder="显示文本，如 正常" />
        </el-form-item>
        <el-form-item label="值" prop="value">
          <el-input v-model="itemForm.value" placeholder="存储值，如 1" />
        </el-form-item>
        <el-form-item label="排序号" prop="sortOrder">
          <el-input-number v-model="itemForm.sortOrder" :min="0" :controls="false" />
        </el-form-item>
        <el-form-item label="状态" prop="status">
          <el-radio-group v-model="itemForm.status">
            <el-radio :value="1">启用</el-radio>
            <el-radio :value="0">停用</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="备注" prop="remark">
          <el-input v-model="itemForm.remark" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="itemDialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="handleSubmitItem">确定</el-button>
        </div>
      </template>
    </el-dialog>
  </PageContainer>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：字典管理页组件。
 *
 * 初学者先看这里：
 *   一个页面里放了两套"列表 + 表单"，所以变量名前缀做了区分：
 *     type*  → 字典类型相关
 *     item*  → 字典数据相关
 *   这样看代码时不容易搞混。
 *
 * 用到的 API / 关键概念：
 *   - GET /api/dict-items?dictType=xxx：用类型编码过滤字典数据；
 *   - 分页参数 page / pageSize 与后端约定一致。
 */
import { onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus'
import { Plus } from '@element-plus/icons-vue'
import PageContainer from '@/components/PageContainer.vue'
import DictTag from '@/components/DictTag.vue'
import {
  createDictItem,
  createDictType,
  deleteDictItem,
  deleteDictType,
  getDictItems,
  getDictTypes,
  updateDictItem,
  updateDictType
} from '@/api/dict'
import type { DictItem, DictType } from '@/types/api'

/** 当前选中的 Tab */
const activeTab = ref('type')
const submitting = ref(false)

/* ---------------- 字典类型 ---------------- */

const typeLoading = ref(false)
const typeList = ref<DictType[]>([])
const typeTotal = ref(0)
/** 下拉框用的字典类型选项 */
const typeOptions = ref<DictType[]>([])

const typeQuery = reactive({
  page: 1,
  pageSize: 10,
  keyword: '',
  status: null as number | null
})

async function loadTypes(): Promise<void> {
  typeLoading.value = true
  try {
    const data = await getDictTypes({
      page: typeQuery.page,
      pageSize: typeQuery.pageSize,
      keyword: typeQuery.keyword || undefined,
      status: typeQuery.status
    })
    typeList.value = data.list ?? []
    typeTotal.value = data.total ?? 0
  } catch {
    typeList.value = []
    typeTotal.value = 0
  } finally {
    typeLoading.value = false
  }
}

/** 单独加载全部字典类型（下拉框用，不分页） */
async function loadTypeOptions(): Promise<void> {
  try {
    const data = await getDictTypes({ page: 1, pageSize: 200 })
    typeOptions.value = data.list ?? []
  } catch {
    typeOptions.value = []
  }
}

function handleSearchType(): void {
  typeQuery.page = 1
  loadTypes()
}

function resetTypeQuery(): void {
  typeQuery.page = 1
  typeQuery.pageSize = 10
  typeQuery.keyword = ''
  typeQuery.status = null
  loadTypes()
}

interface DictTypeForm {
  id: number | null
  dictName: string
  dictType: string
  status: number
  remark: string
}

const typeFormRef = ref<FormInstance>()
const typeDialogVisible = ref(false)
const typeForm = reactive<DictTypeForm>({ id: null, dictName: '', dictType: '', status: 1, remark: '' })

const typeRules: FormRules = {
  dictName: [{ required: true, message: '请输入字典名称', trigger: 'blur' }],
  dictType: [{ required: true, message: '请输入类型编码', trigger: 'blur' }]
}

function openCreateType(): void {
  Object.assign(typeForm, { id: null, dictName: '', dictType: '', status: 1, remark: '' })
  typeDialogVisible.value = true
}

function openEditType(row: DictType): void {
  Object.assign(typeForm, {
    id: row.id,
    dictName: row.dictName,
    dictType: row.dictType,
    status: row.status,
    remark: row.remark
  })
  typeDialogVisible.value = true
}

function resetTypeForm(): void {
  Object.assign(typeForm, { id: null, dictName: '', dictType: '', status: 1, remark: '' })
  typeFormRef.value?.clearValidate()
}

async function handleSubmitType(): Promise<void> {
  if (!typeFormRef.value) return
  const valid = await typeFormRef.value.validate().catch(() => false)
  if (!valid) return

  submitting.value = true
  try {
    const payload = {
      dictName: typeForm.dictName,
      dictType: typeForm.dictType,
      status: typeForm.status,
      remark: typeForm.remark
    }
    if (typeForm.id === null) {
      await createDictType(payload)
      ElMessage.success('新增成功')
    } else {
      await updateDictType(typeForm.id, payload)
      ElMessage.success('修改成功')
    }
    typeDialogVisible.value = false
    loadTypes()
    loadTypeOptions()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  } finally {
    submitting.value = false
  }
}

async function handleDeleteType(row: DictType): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定要删除字典类型「${row.dictName}」吗？`, '提示', {
      type: 'warning',
      confirmButtonText: '确定',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }

  try {
    await deleteDictType(row.id)
    ElMessage.success('删除成功')
    loadTypes()
    loadTypeOptions()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  }
}

/* ---------------- 字典数据 ---------------- */

const itemLoading = ref(false)
const itemList = ref<DictItem[]>([])
const itemTotal = ref(0)

const itemQuery = reactive({
  page: 1,
  pageSize: 10,
  dictType: '',
  keyword: ''
})

async function loadItems(): Promise<void> {
  itemLoading.value = true
  try {
    const data = await getDictItems({
      page: itemQuery.page,
      pageSize: itemQuery.pageSize,
      dictType: itemQuery.dictType || undefined,
      keyword: itemQuery.keyword || undefined
    })
    itemList.value = data.list ?? []
    itemTotal.value = data.total ?? 0
  } catch {
    itemList.value = []
    itemTotal.value = 0
  } finally {
    itemLoading.value = false
  }
}

function handleSearchItem(): void {
  itemQuery.page = 1
  loadItems()
}

function resetItemQuery(): void {
  itemQuery.page = 1
  itemQuery.pageSize = 10
  itemQuery.dictType = ''
  itemQuery.keyword = ''
  loadItems()
}

interface DictItemForm {
  id: number | null
  dictType: string
  label: string
  value: string
  sortOrder: number
  status: number
  remark: string
}

const itemFormRef = ref<FormInstance>()
const itemDialogVisible = ref(false)
const itemForm = reactive<DictItemForm>({
  id: null,
  dictType: '',
  label: '',
  value: '',
  sortOrder: 1,
  status: 1,
  remark: ''
})

const itemRules: FormRules = {
  dictType: [{ required: true, message: '请选择字典类型', trigger: 'change' }],
  label: [{ required: true, message: '请输入标签', trigger: 'blur' }],
  value: [{ required: true, message: '请输入值', trigger: 'blur' }]
}

function openCreateItem(): void {
  Object.assign(itemForm, {
    id: null,
    dictType: itemQuery.dictType,
    label: '',
    value: '',
    sortOrder: 1,
    status: 1,
    remark: ''
  })
  itemDialogVisible.value = true
}

function openEditItem(row: DictItem): void {
  Object.assign(itemForm, {
    id: row.id,
    dictType: row.dictType,
    label: row.label,
    value: row.value,
    sortOrder: row.sortOrder,
    status: row.status,
    remark: row.remark
  })
  itemDialogVisible.value = true
}

function resetItemForm(): void {
  Object.assign(itemForm, {
    id: null,
    dictType: '',
    label: '',
    value: '',
    sortOrder: 1,
    status: 1,
    remark: ''
  })
  itemFormRef.value?.clearValidate()
}

async function handleSubmitItem(): Promise<void> {
  if (!itemFormRef.value) return
  const valid = await itemFormRef.value.validate().catch(() => false)
  if (!valid) return

  submitting.value = true
  try {
    const payload = {
      dictType: itemForm.dictType,
      label: itemForm.label,
      value: itemForm.value,
      sortOrder: itemForm.sortOrder,
      status: itemForm.status,
      remark: itemForm.remark
    }
    if (itemForm.id === null) {
      await createDictItem(payload)
      ElMessage.success('新增成功')
    } else {
      await updateDictItem(itemForm.id, payload)
      ElMessage.success('修改成功')
    }
    itemDialogVisible.value = false
    loadItems()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  } finally {
    submitting.value = false
  }
}

async function handleDeleteItem(row: DictItem): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定要删除字典数据「${row.label}」吗？`, '提示', {
      type: 'warning',
      confirmButtonText: '确定',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }

  try {
    await deleteDictItem(row.id)
    ElMessage.success('删除成功')
    loadItems()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  }
}

onMounted(async () => {
  await loadTypes()
  await loadTypeOptions()
})
</script>
