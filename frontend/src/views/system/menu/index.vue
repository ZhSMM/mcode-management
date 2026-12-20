<!--
  在架构中的位置：菜单管理页（动态路由：views/system/menu/index）。
  初学者先看这里：
    本页做什么：
      1. 用**树形表格**展示菜单（目录 M / 菜单 C / 按钮 F）；
      2. 新增、编辑、删除菜单；
      3. 菜单是"权限的唯一来源"：在��里新增一个按钮类型（F）的菜单并填上权限码，
         后端就会把它算进对应角色的 permissions 集合，前端 v-permission 就能用了。
    关键字段说明（与后端 SysMenu 对应）：
      parentId 上级菜单 id（0 = 顶级）；menuName 菜单名称；
      menuType 类型 M=目录 C=菜单 F=按钮；
      path 路由地址（目录以 / 开头，子菜单用相对路径，按钮为空）；
      component 组件路径（目录固定 Layout，按钮为空，菜单形如 views/system/user/index）；
      redirect 重定向地址；icon 图标名（Element Plus 图标组件名）；
      permission 权限码（按钮必填）；sortOrder 排序号；
      visible 1=侧边栏显示 0=隐藏（路由仍注册）；keepAlive 是否缓存；
      alwaysShow 是否总是显示父级；status 1=启用 0=停用。
    想改 X 该动哪里：
      想改菜单接口 → src/api/menu.ts；
      想改表单字段 → 本文件的 form 表单区。
  用到的 API / 关键概念：
    - el-table 的 row-key + tree-props：树形表格；
    - el-tree-select：上级菜单选择器。
-->
<template>
  <PageContainer title="菜单管理">
    <el-card shadow="never">
      <el-form :inline="true" class="search-form" @submit.prevent="handleSearch">
        <el-form-item label="关键字">
          <el-input
            v-model="query.keyword"
            placeholder="菜单名称 / 权限码"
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
        <el-button v-permission="'system:menu:create'" type="primary" @click="openCreate">
          <el-icon><Plus /></el-icon>新增菜单
        </el-button>
        <el-button :loading="loading" @click="loadData">刷新</el-button>
      </div>

      <!-- 树形表格：row-key 指定每行的唯一标识，tree-props 指定子节点字段名 -->
      <el-table
        v-loading="loading"
        :data="menuTree"
        row-key="id"
        border
        default-expand-all
        :tree-props="{ children: 'children' }"
      >
        <el-table-column prop="menuName" label="菜单名称" min-width="200" />
        <el-table-column label="类型" width="90">
          <template #default="{ row }">
            <el-tag :type="menuTypeTag(row.menuType)" size="small">{{ menuTypeText(row.menuType) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="icon" label="图标" width="100">
          <template #default="{ row }">
            <el-icon v-if="hasIcon(row.icon)"><component :is="row.icon" /></el-icon>
            <span v-else class="text-muted">-</span>
          </template>
        </el-table-column>
        <el-table-column prop="sortOrder" label="排序" width="70" />
        <el-table-column prop="permission" label="权限码" min-width="170">
          <template #default="{ row }">
            <span v-if="row.permission">{{ row.permission }}</span>
            <span v-else class="text-muted">-</span>
          </template>
        </el-table-column>
        <el-table-column prop="path" label="路由地址" min-width="140" show-overflow-tooltip />
        <el-table-column prop="component" label="组件路径" min-width="190" show-overflow-tooltip />
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <DictTag :value="row.status" />
          </template>
        </el-table-column>
        <el-table-column label="操作" width="150" fixed="right">
          <template #default="{ row }">
            <el-button
              v-permission="'system:menu:update'"
              link
              type="primary"
              size="small"
              @click="openEdit(row)"
            >
              编辑
            </el-button>
            <el-button
              v-permission="'system:menu:delete'"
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
    </el-card>

    <!-- 新增 / 编辑菜单 -->
    <el-dialog
      v-model="dialogVisible"
      :title="form.id === null ? '新增菜单' : '编辑菜单'"
      width="720px"
      destroy-on-close
      @closed="resetForm"
    >
      <el-form ref="formRef" :model="form" :rules="rules" label-width="100px">
        <el-row :gutter="12">
          <el-col :span="12">
            <el-form-item label="菜单名称" prop="menuName">
              <el-input v-model="form.menuName" placeholder="如 用户管理" />
            </el-form-item>
          </el-col>
          <el-col :span="12">
            <el-form-item label="菜单类型" prop="menuType">
              <el-radio-group v-model="form.menuType">
                <el-radio-button value="M">目录</el-radio-button>
                <el-radio-button value="C">菜单</el-radio-button>
                <el-radio-button value="F">按钮</el-radio-button>
              </el-radio-group>
            </el-form-item>
          </el-col>
        </el-row>

        <el-form-item label="上级菜单" prop="parentId">
          <el-tree-select
            v-model="form.parentId"
            :data="parentOptions"
            :props="{ label: 'menuName', value: 'id', children: 'children' }"
            check-strictly
            clearable
            placeholder="不选则为顶级菜单"
          />
        </el-form-item>

        <!-- 按钮类型没有路由地址与组件路径 -->
        <el-form-item v-if="form.menuType !== 'F'" label="路由地址" prop="path">
          <el-input v-model="form.path" placeholder="目录以 / 开头，子菜单用相对路径，如 user" />
        </el-form-item>

        <el-form-item v-if="form.menuType !== 'F'" label="组件路径" prop="component">
          <el-input
            v-model="form.component"
            :placeholder="form.menuType === 'M' ? '目录固定填 Layout' : '如 views/system/user/index'"
          />
        </el-form-item>

        <el-form-item v-if="form.menuType === 'M'" label="重定向" prop="redirect">
          <el-input v-model="form.redirect" placeholder="如 /system/user" />
        </el-form-item>

        <el-form-item label="图标" prop="icon">
          <el-input v-model="form.icon" placeholder="Element Plus 图标名，如 User" />
          <span v-if="form.icon && hasIcon(form.icon)" class="text-muted ml-8">
            <el-icon><component :is="form.icon" /></el-icon>
          </span>
        </el-form-item>

        <el-form-item label="权限码" prop="permission">
          <el-input v-model="form.permission" placeholder="按钮必填，如 system:user:create" />
        </el-form-item>

        <el-row :gutter="12">
          <el-col :span="12">
            <el-form-item label="排序号" prop="sortOrder">
              <el-input-number v-model="form.sortOrder" :min="0" :controls="false" />
            </el-form-item>
          </el-col>
          <el-col :span="12">
            <el-form-item label="状态" prop="status">
              <el-radio-group v-model="form.status">
                <el-radio :value="1">启用</el-radio>
                <el-radio :value="0">停用</el-radio>
              </el-radio-group>
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="12">
          <el-col :span="8">
            <el-form-item label="侧边栏显示" prop="visible">
              <el-radio-group v-model="form.visible">
                <el-radio :value="1">显示</el-radio>
                <el-radio :value="0">隐藏</el-radio>
              </el-radio-group>
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item label="缓存页面" prop="keepAlive">
              <el-radio-group v-model="form.keepAlive">
                <el-radio :value="1">是</el-radio>
                <el-radio :value="0">否</el-radio>
              </el-radio-group>
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item label="总显父级" prop="alwaysShow">
              <el-radio-group v-model="form.alwaysShow">
                <el-radio :value="1">是</el-radio>
                <el-radio :value="0">否</el-radio>
              </el-radio-group>
            </el-form-item>
          </el-col>
        </el-row>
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
 * 在架构中的位置：菜单管理页组件。
 *
 * 初学者先看这里：
 *   后端 GET /api/menus 返回的是**扁平列表**，但界面要展示成树，
 *   所以前端用 buildTree() 把扁平数据按 parentId 组装成树。
 *   el-table 展示树形数据只需要两个属性：
 *     row-key="id"（每行唯一标识）+ :tree-props="{ children: 'children' }"（子节点字段名）。
 *
 * 用到的 API / 关键概念：
 *   - GET/POST/PUT/DELETE /api/menus；
 *   - el-tree-select：选择上级菜单；
 *   - hasIcon：校验图标名是否存在，避免渲染出空白。
 */
import { computed, onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus'
import { Plus } from '@element-plus/icons-vue'
import PageContainer from '@/components/PageContainer.vue'
import DictTag from '@/components/DictTag.vue'
import { createMenu, deleteMenu, getMenus, updateMenu } from '@/api/menu'
import { hasIcon } from '@/utils/icon'
import type { MenuType, SysMenu } from '@/types/api'

/** 菜单表单数据 */
interface MenuFormModel {
  id: number | null
  parentId: number
  menuName: string
  menuType: MenuType
  path: string
  component: string
  redirect: string
  icon: string
  permission: string
  sortOrder: number
  visible: number
  keepAlive: number
  alwaysShow: number
  status: number
}

/** 带 children 的菜单节点（表格与选择器都要用） */
interface MenuNode extends SysMenu {
  children: MenuNode[]
}

const loading = ref(false)
const submitting = ref(false)
/** 扁平菜单列表 */
const flatMenus = ref<SysMenu[]>([])

/** 查询条件 */
const query = reactive({
  keyword: '',
  status: null as number | null
})

/**
 * 把扁平菜单列表组装成树。
 * 做什么：按 parentId 建立父子关系，parentId = 0 的当根节点。
 * 为什么：后端返回的是扁平结构（方便分页/搜索），前端按需组树最灵活。
 */
function buildTree(items: SysMenu[]): MenuNode[] {
  const map = new Map<number, MenuNode>()
  items.forEach((item) => map.set(item.id, { ...item, children: [] }))

  const roots: MenuNode[] = []
  map.forEach((node) => {
    const parent = node.parentId ? map.get(node.parentId) : undefined
    if (parent && parent !== node) {
      parent.children.push(node)
    } else {
      roots.push(node)
    }
  })
  return roots
}

/** 树形表格数据 */
const menuTree = computed<MenuNode[]>(() => buildTree(flatMenus.value))

/** 上级菜单选项：编辑时排除自己，避免把自己设为自己的父级 */
const parentOptions = computed<MenuNode[]>(() => {
  const tree = buildTree(flatMenus.value)
  if (form.id === null) return tree
  return removeNode(tree, form.id)
})

/** 从树里移除指定节点（用于排除自己） */
function removeNode(nodes: MenuNode[], id: number): MenuNode[] {
  return nodes
    .filter((node) => node.id !== id)
    .map((node) => ({ ...node, children: removeNode(node.children, id) }))
}

/** 菜单类型的中文与颜色 */
function menuTypeText(type: MenuType): string {
  if (type === 'M') return '目录'
  if (type === 'C') return '菜单'
  return '按钮'
}

function menuTypeTag(type: MenuType): 'primary' | 'success' | 'warning' {
  if (type === 'M') return 'primary'
  if (type === 'C') return 'success'
  return 'warning'
}

/** 加载菜单列表 */
async function loadData(): Promise<void> {
  loading.value = true
  try {
    const data = await getMenus({
      keyword: query.keyword || undefined,
      status: query.status
    })
    flatMenus.value = data.list ?? []
  } catch {
    flatMenus.value = []
  } finally {
    loading.value = false
  }
}

function handleSearch(): void {
  loadData()
}

function handleReset(): void {
  query.keyword = ''
  query.status = null
  loadData()
}

/* ---------------- 新增 / 编辑 ---------------- */

const formRef = ref<FormInstance>()
const dialogVisible = ref(false)

/** 创建一份空表单 */
function createEmptyForm(): MenuFormModel {
  return {
    id: null,
    parentId: 0,
    menuName: '',
    menuType: 'C',
    path: '',
    component: '',
    redirect: '',
    icon: '',
    permission: '',
    sortOrder: 1,
    visible: 1,
    keepAlive: 1,
    alwaysShow: 0,
    status: 1
  }
}

const form = reactive<MenuFormModel>(createEmptyForm())

const rules: FormRules = {
  menuName: [{ required: true, message: '请输入菜单名称', trigger: 'blur' }],
  menuType: [{ required: true, message: '请选择菜单类型', trigger: 'change' }]
}

function openCreate(): void {
  Object.assign(form, createEmptyForm())
  dialogVisible.value = true
}

function openEdit(row: SysMenu): void {
  Object.assign(form, {
    id: row.id,
    parentId: row.parentId,
    menuName: row.menuName,
    menuType: row.menuType,
    path: row.path ?? '',
    component: row.component ?? '',
    redirect: row.redirect ?? '',
    icon: row.icon ?? '',
    permission: row.permission ?? '',
    sortOrder: row.sortOrder,
    visible: row.visible,
    keepAlive: row.keepAlive,
    alwaysShow: row.alwaysShow,
    status: row.status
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

  // 按钮类型没有路由地址与组件，统一传 null（后端字段允许为空）
  const isButton = form.menuType === 'F'
  const payload = {
    parentId: form.parentId,
    menuName: form.menuName,
    menuType: form.menuType,
    path: isButton ? null : form.path || null,
    component: isButton ? null : form.component || null,
    redirect: form.menuType === 'M' ? form.redirect || null : null,
    icon: form.icon || null,
    permission: form.permission || null,
    sortOrder: form.sortOrder,
    visible: form.visible,
    keepAlive: form.keepAlive,
    alwaysShow: form.alwaysShow,
    status: form.status
  }

  submitting.value = true
  try {
    if (form.id === null) {
      await createMenu(payload)
      ElMessage.success('新增成功，重新登录后菜单生效')
    } else {
      await updateMenu(form.id, payload)
      ElMessage.success('修改成功，重新登录后菜单生效')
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

async function handleDelete(row: SysMenu): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定要删除菜单「${row.menuName}」吗？`, '提示', {
      type: 'warning',
      confirmButtonText: '确定',
      cancelButtonText: '取消'
    })
  } catch {
    return
  }

  try {
    await deleteMenu(row.id)
    ElMessage.success('删除成功')
    loadData()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  }
}

onMounted(loadData)
</script>
