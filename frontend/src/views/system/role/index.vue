<!--
  在架构中的位置：角色管理页（动态路由：views/system/role/index）。
  初学者先看这里：
    本页做什么：
      1. 分页展示角色列表（角色标识 / 名称 / 用户数 / 状态 / 备注）；
      2. 新增、编辑、删除角色；
      3. 「分配权限」：用 el-tree 勾选菜单树，决定这个角色能看到哪些菜单、
         能用哪些按钮（后端会根据勾选的菜单算出该角色的权限码集合）。
    关键字段说明：
      roleCode 角色标识（如 admin，创建后一般不改）；roleName 角色名称；
      status 1=启用 0=停用；remark 备注；userCount 该角色下的用户数。
    想改 X 该动哪里：
      想改角色接口 → src/api/role.ts；
      想改菜单树来源 → src/api/menu.ts 的 getMenuTree()。
  用到的 API / 关键概念：
    - GET /api/roles、GET /api/menus/tree、GET /api/roles/{id}/menus、PUT /api/roles/{id}/menus；
    - el-tree + show-checkbox：树形勾选；
    - v-permission：按钮级权限控制。
-->
<template>
  <PageContainer title="角色管理">
    <el-card shadow="never">
      <!-- 搜索区 -->
      <el-form :inline="true" class="search-form" @submit.prevent="handleSearch">
        <el-form-item label="关键字">
          <el-input
            v-model="query.keyword"
            placeholder="角色标识 / 名称"
            clearable
            class="w-200"
            @keyup.enter="handleSearch"
          />
        </el-form-item>
        <el-form-item label="状态">
          <el-select v-model="query.status" placeholder="全部" clearable class="w-120">
            <el-option label="启用" :value="1" />
            <el-option label="停用" :value="0" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleSearch">查询</el-button>
          <el-button @click="handleReset">重置</el-button>
        </el-form-item>
      </el-form>

      <div class="toolbar">
        <el-button v-permission="'system:role:create'" type="primary" @click="openCreate">
          <el-icon><Plus /></el-icon>新增角色
        </el-button>
        <el-button :loading="loading" @click="loadData">刷新</el-button>
      </div>

      <el-table v-loading="loading" :data="list" border stripe>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column prop="roleCode" label="角色标识" width="150" />
        <el-table-column prop="roleName" label="角色名称" min-width="150" />
        <el-table-column prop="userCount" label="用户数" width="100" />
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <DictTag :value="row.status" />
          </template>
        </el-table-column>
        <el-table-column prop="remark" label="备注" min-width="180" show-overflow-tooltip />
        <el-table-column prop="createdAt" label="创建时间" width="180" />
        <el-table-column label="操作" width="220" fixed="right">
          <template #default="{ row }">
            <el-button
              v-permission="'system:role:update'"
              link
              type="primary"
              size="small"
              @click="openEdit(row)"
            >
              编辑
            </el-button>
            <el-button
              v-permission="'system:role:assign'"
              link
              type="success"
              size="small"
              @click="openAssignMenus(row)"
            >
              分配权限
            </el-button>
            <el-button
              v-permission="'system:role:delete'"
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

    <!-- 新增 / 编辑角色 -->
    <el-dialog
      v-model="dialogVisible"
      :title="form.id === null ? '新增角色' : '编辑角色'"
      width="520px"
      destroy-on-close
      @closed="resetForm"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="90px">
        <el-form-item label="角色标识" prop="roleCode">
          <el-input v-model="form.roleCode" placeholder="如 admin，英文唯一标识" />
        </el-form-item>
        <el-form-item label="角色名称" prop="roleName">
          <el-input v-model="form.roleName" placeholder="如 超级管理员" />
        </el-form-item>
        <el-form-item label="状态" prop="status">
          <el-radio-group v-model="form.status">
            <el-radio :value="1">启用</el-radio>
            <el-radio :value="0">停用</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="备注" prop="remark">
          <el-input v-model="form.remark" type="textarea" :rows="2" placeholder="请输入备注" />
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="dialogVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="handleSubmit">确定</el-button>
        </div>
      </template>
    </el-dialog>

    <!-- 分配权限（菜单树勾选） -->
    <el-dialog v-model="assignVisible" title="分配权限" width="560px" destroy-on-close>
      <el-alert
        type="info"
        show-icon
        :closable="false"
        title="勾选的菜单决定该角色能看到的侧边栏；勾选的按钮决定该角色可用的操作权限。"
        class="mb-12"
      />
      <div v-loading="menuLoading" class="assign-tree">
        <el-tree
          ref="treeRef"
          :data="menuTree"
          node-key="id"
          show-checkbox
          default-expand-all
          :props="{ label: 'menuName', children: 'children' }"
        >
          <template #default="{ data }">
            <span>
              {{ data.menuName }}
              <el-tag v-if="data.menuType === 'F'" size="small" type="warning">按钮</el-tag>
            </span>
          </template>
        </el-tree>
      </div>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="assignVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="handleAssignMenus">确定</el-button>
        </div>
      </template>
    </el-dialog>
  </PageContainer>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：角色管理页组件。
 *
 * 初学者先看这里：
 *   「分配权限」的完整流程（三个接口）：
 *     1. GET /api/menus/tree        → 拿到整棵菜单树，渲染成 el-tree；
 *     2. GET /api/roles/{id}/menus  → 拿到该角色已勾选的菜单 id，回显勾选状态；
 *     3. PUT /api/roles/{id}/menus  → 把新的 id 数组保存回去。
 *
 *   勾选时用 `getCheckedKeys()`（完全勾选的节点）**加上**
 *   `getHalfCheckedKeys()`（半勾选的父节点），
 *   这样父目录也会被记录进去，后端才能正确算出"这个角色能看到哪些菜单"。
 *
 * 用到的 API / 关键概念：
 *   - el-tree 的 node-key / show-checkbox / getCheckedKeys；
 *   - nextTick：等 DOM 渲染完再设置勾选状态，否则树还没渲染出来。
 */
import { nextTick, onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus'
import { Plus } from '@element-plus/icons-vue'
import { ElTree } from 'element-plus'
import PageContainer from '@/components/PageContainer.vue'
import DictTag from '@/components/DictTag.vue'
import { assignRoleMenus, createRole, deleteRole, getRoleMenus, getRoles, updateRole } from '@/api/role'
import { getMenuTree } from '@/api/menu'
import type { MenuTreeNode, SysRole } from '@/types/api'

/** 角色表单数据 */
interface RoleFormModel {
  id: number | null
  roleCode: string
  roleName: string
  status: number
  remark: string
}

const loading = ref(false)
const submitting = ref(false)
const list = ref<SysRole[]>([])
const total = ref(0)

/** 查询条件 */
const query = reactive({
  page: 1,
  pageSize: 10,
  keyword: '',
  status: null as number | null
})

/** 加载列表 */
async function loadData(): Promise<void> {
  loading.value = true
  try {
    const data = await getRoles({
      page: query.page,
      pageSize: query.pageSize,
      keyword: query.keyword || undefined,
      status: query.status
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
  query.status = null
  loadData()
}

/* ---------------- 新增 / 编辑 ---------------- */

const formRef = ref<FormInstance>()
const dialogVisible = ref(false)

/** 创建一份空表单 */
function createEmptyForm(): RoleFormModel {
  return { id: null, roleCode: '', roleName: '', status: 1, remark: '' }
}

const form = reactive<RoleFormModel>(createEmptyForm())

const rules: FormRules = {
  roleCode: [{ required: true, message: '请输入角色标识', trigger: 'blur' }],
  roleName: [{ required: true, message: '请输入角色名称', trigger: 'blur' }]
}

function openCreate(): void {
  Object.assign(form, createEmptyForm())
  dialogVisible.value = true
}

function openEdit(row: SysRole): void {
  Object.assign(form, {
    id: row.id,
    roleCode: row.roleCode,
    roleName: row.roleName,
    status: row.status,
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
      roleCode: form.roleCode,
      roleName: form.roleName,
      status: form.status,
      remark: form.remark
    }
    if (form.id === null) {
      await createRole(payload)
      ElMessage.success('新增成功')
    } else {
      await updateRole(form.id, payload)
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

/* ---------------- 分配权限 ---------------- */

/** 树组件实例（用来读取勾选状态） */
const treeRef = ref<InstanceType<typeof ElTree> | null>(null)
/** 分配权限对话框 */
const assignVisible = ref(false)
/** 菜单树加载中 */
const menuLoading = ref(false)
/** 菜单树数据 */
const menuTree = ref<MenuTreeNode[]>([])
/** 正在分配权限的角色 */
const assignTarget = ref<SysRole | null>(null)

/**
 * 打开分配权限对话框。
 * 做什么：拉菜单树 + 拉该角色已勾选的 id，等树渲染完再回显勾选。
 */
async function openAssignMenus(row: SysRole): Promise<void> {
  assignTarget.value = row
  assignVisible.value = true
  menuLoading.value = true

  try {
    const [tree, assigned] = await Promise.all([getMenuTree(), getRoleMenus(row.id)])
    menuTree.value = tree ?? []
    const menuIds = assigned?.menuIds ?? []

    // 必须等 el-tree 渲染出来后再设置勾选状态，所以用 nextTick
    await nextTick()
    treeRef.value?.setCheckedKeys(menuIds)
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  } finally {
    menuLoading.value = false
  }
}

/**
 * 保存勾选的菜单。
 * 做什么：合并"完全勾选"和"半勾选"的节点 id，一起提交。
 * 为什么：父目录必须一起保存，否则菜单树会断链。
 */
async function handleAssignMenus(): Promise<void> {
  if (!assignTarget.value) return

  const checked = treeRef.value?.getCheckedKeys() ?? []
  const halfChecked = treeRef.value?.getHalfCheckedKeys() ?? []
  const menuIds = Array.from(new Set([...checked, ...halfChecked])).map((id) => Number(id))

  submitting.value = true
  try {
    await assignRoleMenus(assignTarget.value.id, { menuIds })
    ElMessage.success('分配成功，重新登录后菜单生效')
    assignVisible.value = false
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  } finally {
    submitting.value = false
  }
}

/* ---------------- 删除 ---------------- */

async function handleDelete(row: SysRole): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定要删除角色「${row.roleName}」吗？`, '提示', {
      type: 'warning',
      confirmButtonText: '确定',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }

  try {
    await deleteRole(row.id)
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

<style scoped>
.assign-tree {
  max-height: 420px;
  overflow: auto;
}
</style>
