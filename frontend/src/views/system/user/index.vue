<!--
  在架构中的位置：用户管理页（动态路由：views/system/user/index，对应菜单「系统管理 / 用户管理」）。
  初学者先看这里：
    本页做什么：
      1. 分页展示用户列表，支持关键字（账号/昵称/邮箱）与状态筛选；
      2. 新增 / 编辑用户（对话框表单）；
      3. 重置密码、分配角色、删除用户；
      4. 所有按钮用 v-permission 控制，没权限的按钮**根本不会渲染出来**。
    关键字段说明（与后端 SysUser / UserCreateRequest 对应）：
      username 登录账号（新增后不可改）；password 仅新增时填写；
      nickname 昵称；email 邮箱；phone 手机号；deptId 所属部门 id；
      status 1=启用 0=停用；remark 备注；roleIds 角色 id 数组。
    想改 X 该动哪里：
      想改列表接口 → src/api/user.ts；
      想改部门下拉 → src/api/dept.ts（后端暂未提供部门接口时会降级为手填部门 ID）；
      想改按钮权限码 → 模板里的 v-permission 值。
  用到的 API / 关键概念：
    - el-table + el-pagination：列表与分页；
    - el-dialog + el-form：新增/编辑表单；
    - v-permission：自定义指令，控制按钮显示；
    - ElMessageBox：确认框（删除、重置密码）。
-->
<template>
  <PageContainer title="用户管理">
    <!-- 搜索区 -->
    <el-card shadow="never">
      <el-form :inline="true" class="search-form" @submit.prevent="handleSearch">
        <el-form-item label="关键字">
          <el-input
            v-model="query.keyword"
            placeholder="账号 / 昵称 / 邮箱"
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

      <!-- 工具栏 -->
      <div class="toolbar">
        <el-button v-permission="'system:user:create'" type="primary" @click="openCreate">
          <el-icon><Plus /></el-icon>新增用户
        </el-button>
        <el-button :loading="loading" @click="loadData">刷新</el-button>
      </div>

      <!-- 数据表格 -->
      <el-table v-loading="loading" :data="list" border stripe>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column prop="username" label="账号" min-width="120" />
        <el-table-column prop="nickname" label="昵称" min-width="120" show-overflow-tooltip />
        <el-table-column prop="email" label="邮箱" min-width="180" show-overflow-tooltip />
        <el-table-column prop="phone" label="手机" width="130" />
        <el-table-column prop="deptName" label="部门" width="130">
          <template #default="{ row }">
            <span v-if="row.deptName">{{ row.deptName }}</span>
            <span v-else class="text-muted">-</span>
          </template>
        </el-table-column>
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <DictTag :value="row.status" />
          </template>
        </el-table-column>
        <el-table-column label="角色" min-width="160">
          <template #default="{ row }">
            <el-tag v-for="role in row.roles ?? []" :key="role.id" size="small" class="ml-8">
              {{ role.roleName }}
            </el-tag>
            <span v-if="!row.roles || row.roles.length === 0" class="text-muted">-</span>
          </template>
        </el-table-column>
        <el-table-column label="最后登录" width="180">
          <template #default="{ row }">
            <span v-if="row.lastLoginAt">{{ row.lastLoginAt }}</span>
            <span v-else class="text-muted">从未登录</span>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="260" fixed="right">
          <template #default="{ row }">
            <el-button
              v-permission="'system:user:update'"
              link
              type="primary"
              size="small"
              @click="openEdit(row)"
            >
              编辑
            </el-button>
            <el-button
              v-permission="'system:user:reset-password'"
              link
              type="warning"
              size="small"
              @click="handleResetPassword(row)"
            >
              重置密码
            </el-button>
            <el-button
              v-permission="'system:user:update'"
              link
              type="success"
              size="small"
              @click="openAssignRoles(row)"
            >
              分配角色
            </el-button>
            <el-button
              v-permission="'system:user:delete'"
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

      <!-- 分页 -->
      <div class="pagination-wrapper">
        <el-pagination
          v-model:current-page="query.page"
          v-model:page-size="query.pageSize"
          :total="total"
          :page-sizes="[10, 20, 50, 100]"
          layout="total, sizes, prev, pager, next, jumper"
          @size-change="loadData"
          @current-change="loadData"
        />
      </div>
    </el-card>

    <!-- 新增 / 编辑对话框 -->
    <el-dialog
      v-model="dialogVisible"
      :title="isEdit ? '编辑用户' : '新增用户'"
      width="640px"
      destroy-on-close
      @closed="resetForm"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="90px">
        <el-form-item label="账号" prop="username">
          <el-input v-model="form.username" :disabled="isEdit" placeholder="请输入登录账号" />
        </el-form-item>
        <el-form-item v-if="!isEdit" label="密码" prop="password">
          <el-input v-model="form.password" type="password" show-password placeholder="请输入初始密码" />
        </el-form-item>
        <el-form-item label="昵称" prop="nickname">
          <el-input v-model="form.nickname" placeholder="请输入昵称" />
        </el-form-item>
        <el-form-item label="邮箱" prop="email">
          <el-input v-model="form.email" placeholder="请输入邮箱" />
        </el-form-item>
        <el-form-item label="手机" prop="phone">
          <el-input v-model="form.phone" placeholder="请输入手机号" />
        </el-form-item>
        <el-form-item label="部门" prop="deptId">
          <!-- 能拿到部门列表就用树形选择器，拿不到就退化成手填部门 ID -->
          <el-tree-select
            v-if="deptTree.length > 0"
            v-model="form.deptId"
            :data="deptTree"
            :props="{ label: 'deptName', value: 'id', children: 'children' }"
            check-strictly
            clearable
            placeholder="请选择部门"
          />
          <el-input-number
            v-else
            v-model="form.deptId"
            :min="0"
            :controls="false"
            placeholder="后端未提供部门接口，请直接填写部门 ID"
            class="w-200"
          />
        </el-form-item>
        <el-form-item label="状态" prop="status">
          <el-radio-group v-model="form.status">
            <el-radio :value="1">启用</el-radio>
            <el-radio :value="0">停用</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="角色" prop="roleIds">
          <el-select v-model="form.roleIds" multiple placeholder="请选择角色" class="w-200">
            <el-option v-for="role in roleOptions" :key="role.id" :label="role.roleName" :value="role.id" />
          </el-select>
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

    <!-- 分配角色对话框 -->
    <el-dialog v-model="assignVisible" title="分配角色" width="480px" destroy-on-close>
      <el-form label-width="80px">
        <el-form-item label="用户">
          <span>{{ assignTarget?.nickname || assignTarget?.username }}</span>
        </el-form-item>
        <el-form-item label="角色">
          <el-select v-model="assignRoleIds" multiple placeholder="请选择角色" class="w-200">
            <el-option v-for="role in roleOptions" :key="role.id" :label="role.roleName" :value="role.id" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="assignVisible = false">取消</el-button>
          <el-button type="primary" :loading="submitting" @click="handleAssignRoles">确定</el-button>
        </div>
      </template>
    </el-dialog>
  </PageContainer>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：用户管理页组件。
 *
 * 初学者先看这里：
 *   这是一个典型的"列表页"三段式结构：
 *     ① 搜索表单（query 对象 + handleSearch）
 *     ② 表格（list 数据 + loadData 加载）
 *     ③ 对话框表单（form 对象 + handleSubmit）
 *   状态都放在 reactive/ref 里，改动后模板自动更新。
 *
 * 用到的 API / 关键概念：
 *   - GET/POST/PUT/DELETE /api/users 系列接口（见 src/api/user.ts）；
 *   - v-permission 指令：按权限码隐藏按钮；
 *   - ElMessageBox.confirm / prompt：确认框与输入框。
 */
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus'
import { Plus } from '@element-plus/icons-vue'
import PageContainer from '@/components/PageContainer.vue'
import DictTag from '@/components/DictTag.vue'
import {
  assignUserRoles,
  createUser,
  deleteUser,
  getUsers,
  resetPassword,
  updateUser
} from '@/api/user'
import { getRoles } from '@/api/role'
import { buildDeptTree, getDeptOptions } from '@/api/dept'
import type { DeptOption, SysRole, SysUser } from '@/types/api'

/** 对话框表单的数据结构 */
interface UserFormModel {
  id: number | null
  username: string
  password: string
  nickname: string
  email: string
  phone: string
  deptId: number | null
  status: number
  remark: string
  roleIds: number[]
}

/** 列表加载中 */
const loading = ref(false)
/** 提交中 */
const submitting = ref(false)

/** 列表数据与总数 */
const list = ref<SysUser[]>([])
const total = ref(0)

/** 查询条件（分页参数也在里面） */
const query = reactive({
  page: 1,
  pageSize: 10,
  keyword: '',
  status: null as number | null
})

/** 角色下拉选项 */
const roleOptions = ref<SysRole[]>([])

/** 部门树（取不到时为空数组，模板会自动降级） */
const deptTree = ref<DeptOption[]>([])

/* ---------------- 列表相关 ---------------- */

/**
 * 加载用户列表。
 * 做什么：按 query 的条件请求分页数据，把结果放进 list / total。
 * 为什么用 try/catch/finally：出错时也要把 loading 关掉，否则页面一直转圈。
 */
async function loadData(): Promise<void> {
  loading.value = true
  try {
    const data = await getUsers({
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

/** 点击查询：回到第 1 页再查 */
function handleSearch(): void {
  query.page = 1
  loadData()
}

/** 重置查询条件 */
function handleReset(): void {
  query.page = 1
  query.pageSize = 10
  query.keyword = ''
  query.status = null
  loadData()
}

/* ---------------- 新增 / 编辑 ---------------- */

/** 表单组件实例 */
const formRef = ref<FormInstance>()
/** 对话框是否显示 */
const dialogVisible = ref(false)

/**
 * 是否是编辑模式。
 * 做什么：根据表单里有没有 id 判断（有 id = 改已有用户，没 id = 新增）。
 * 为什么：用 computed 而不是普通变量：openCreate / openEdit 会改 form.id，
 *   模板里的标题、密码输入框都要跟着变，computed 才能自动更新。
 */
const isEdit = computed(() => form.id !== null)

/** 表单初始值 */
function createEmptyForm(): UserFormModel {
  return {
    id: null,
    username: '',
    password: '',
    nickname: '',
    email: '',
    phone: '',
    deptId: null,
    status: 1,
    remark: '',
    roleIds: []
  }
}

const form = reactive<UserFormModel>(createEmptyForm())

/** 表单校验规则 */
const rules: FormRules = {
  username: [{ required: true, message: '请输入账号', trigger: 'blur' }],
  password: [{ required: true, min: 6, message: '密码至少 6 位', trigger: 'blur' }],
  nickname: [{ required: true, message: '请输入昵称', trigger: 'blur' }],
  email: [{ type: 'email', message: '邮箱格式不正确', trigger: 'blur' }]
}

/** 打开新增对话框 */
function openCreate(): void {
  Object.assign(form, createEmptyForm())
  dialogVisible.value = true
}

/** 打开编辑对话框：把行数据回填到表单 */
function openEdit(row: SysUser): void {
  Object.assign(form, {
    id: row.id,
    username: row.username,
    password: '',
    nickname: row.nickname,
    email: row.email,
    phone: row.phone,
    deptId: row.deptId,
    status: row.status,
    remark: row.remark,
    roleIds: (row.roles ?? []).map((role) => role.id)
  })
  dialogVisible.value = true
}

/** 对话框关闭后清空表单，避免下次打开时残留上一次的数据 */
function resetForm(): void {
  Object.assign(form, createEmptyForm())
  formRef.value?.clearValidate()
}

/**
 * 提交表单。
 * 做什么：新增调 createUser；编辑调 updateUser，再调用 assignUserRoles 同步角色。
 * 为什么角色要单独调一次：后端把"分配角色"设计成了独立接口 PUT /users/{id}/roles。
 */
async function handleSubmit(): Promise<void> {
  if (!formRef.value) return
  const valid = await formRef.value.validate().catch(() => false)
  if (!valid) return

  submitting.value = true
  try {
    if (form.id === null) {
      await createUser({
        username: form.username,
        password: form.password,
        nickname: form.nickname,
        email: form.email,
        phone: form.phone,
        deptId: form.deptId,
        status: form.status,
        remark: form.remark,
        roleIds: form.roleIds
      })
      ElMessage.success('新增成功')
    } else {
      await updateUser(form.id, {
        nickname: form.nickname,
        email: form.email,
        phone: form.phone,
        deptId: form.deptId,
        status: form.status,
        remark: form.remark
      })
      // 角色是独立接口，这里同步一次
      await assignUserRoles(form.id, { roleIds: form.roleIds })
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

/* ---------------- 重置密码 ---------------- */

/**
 * 重置密码。
 * 做什么：弹出一个输入框让管理员输入新密码，确认后调 PUT /users/{id}/password。
 * 为什么用 ElMessageBox.prompt：省得自己再写一个弹窗对话框。
 */
async function handleResetPassword(row: SysUser): Promise<void> {
  let password = ''
  try {
    const result = await ElMessageBox.prompt(
      `为用户「${row.username}」设置新密码（至少 6 位）`,
      '重置密码',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        inputType: 'password',
        inputValidator: (value: string) =>
          value && value.length >= 6 ? true : '密码至少 6 位'
      }
    )
    password = result.value
  } catch {
    // 用户取消
    return
  }

  try {
    await resetPassword(row.id, { password })
    ElMessage.success('密码已重置')
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  }
}

/* ---------------- 分配角色 ---------------- */

/** 分配角色对话框是否显示 */
const assignVisible = ref(false)
/** 正在分配角色的用户 */
const assignTarget = ref<SysUser | null>(null)
/** 选中的角色 id */
const assignRoleIds = ref<number[]>([])

/** 打开分配角色对话框 */
function openAssignRoles(row: SysUser): void {
  assignTarget.value = row
  assignRoleIds.value = (row.roles ?? []).map((role) => role.id)
  assignVisible.value = true
}

/** 确认分配角色 */
async function handleAssignRoles(): Promise<void> {
  if (!assignTarget.value) return
  submitting.value = true
  try {
    await assignUserRoles(assignTarget.value.id, { roleIds: assignRoleIds.value })
    ElMessage.success('分配成功')
    assignVisible.value = false
    loadData()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  } finally {
    submitting.value = false
  }
}

/* ---------------- 删除 ---------------- */

/** 删除用户（带二次确认） */
async function handleDelete(row: SysUser): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定要删除用户「${row.username}」吗？`, '提示', {
      type: 'warning',
      confirmButtonText: '确定',
      cancelButtonText: '取消'
    })
  } catch {
    // 用户取消
    return
  }

  try {
    await deleteUser(row.id)
    ElMessage.success('删除成功')
    // 删掉当前页最后一条时，自动退一页，避免停在空白页
    if (list.value.length === 1 && query.page > 1) {
      query.page -= 1
    }
    loadData()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  }
}

/* ---------------- 初始化 ---------------- */

onMounted(async () => {
  await loadData()
  // 角色下拉与部门树是"辅助数据"，失败了也不影响主列表
  try {
    const roleData = await getRoles({ page: 1, pageSize: 200 })
    roleOptions.value = roleData.list ?? []
  } catch {
    roleOptions.value = []
  }
  deptTree.value = buildDeptTree(await getDeptOptions())
})
</script>
