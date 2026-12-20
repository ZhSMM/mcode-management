<!--
  在架构中的位置：个人中心（静态路由 /profile）。
  初学者先看这里：
    本页做什么：展示当前登录用户的资料、角色、权限码，
      并在有权限时允许修改昵称/邮箱/手机（复用后端 PUT /users/{id} 接口）。
    关键字段说明：
      nickname 昵称；email 邮箱；phone 手机号；avatar 头像地址。
    想改 X 该动这里：
      想改可编辑字段 → 本页 form 表单；
      想改保存接口 → src/api/user.ts 的 updateUser()。
  用到的 API / 关键概念：
    - user store：当前用户信息与权限码；
    - v-permission="'system:user:update'"：没有修改权限时，"编辑资料"按钮不显示。
-->
<template>
  <PageContainer title="个人中心">
    <el-row :gutter="16">
      <el-col :span="10">
        <el-card shadow="never" header="账号信息">
          <div class="profile-header">
            <el-avatar :size="72" :src="userStore.user?.avatar || undefined">
              {{ avatarText }}
            </el-avatar>
            <h3 class="profile-header__name">{{ userStore.displayName }}</h3>
            <p class="text-muted">{{ userStore.user?.username }}</p>
            <div>
              <el-tag v-for="role in userStore.roles" :key="role" size="small" class="ml-8">{{ role }}</el-tag>
            </div>
          </div>

          <el-descriptions class="mt-16" :column="1" border>
            <el-descriptions-item label="所属部门">{{ userStore.user?.deptName || '-' }}</el-descriptions-item>
            <el-descriptions-item label="权限码数量">{{ userStore.permissions.length }}</el-descriptions-item>
          </el-descriptions>
        </el-card>
      </el-col>

      <el-col :span="14">
        <el-card shadow="never" header="基本资料">
          <el-form ref="formRef" :model="form" :rules="rules" label-width="80px">
            <el-form-item label="账号">
              <el-input :model-value="userStore.user?.username" disabled />
            </el-form-item>
            <el-form-item label="昵称" prop="nickname">
              <el-input v-model="form.nickname" :disabled="!canEdit" />
            </el-form-item>
            <el-form-item label="邮箱" prop="email">
              <el-input v-model="form.email" :disabled="!canEdit" />
            </el-form-item>
            <el-form-item label="手机" prop="phone">
              <el-input v-model="form.phone" :disabled="!canEdit" />
            </el-form-item>
            <el-form-item v-if="canEdit">
              <el-button type="primary" :loading="submitting" @click="handleSave">保存</el-button>
            </el-form-item>
            <el-alert
              v-else
              type="warning"
              show-icon
              :closable="false"
              title="当前账号没有 system:user:update 权限，只能查看资料。"
            />
          </el-form>
        </el-card>

        <el-card class="mt-16" shadow="never" header="我的权限码">
          <el-tag v-for="code in userStore.permissions" :key="code" size="small" type="info" class="ml-8">
            {{ code }}
          </el-tag>
          <span v-if="userStore.permissions.length === 0" class="text-muted">暂无权限码</span>
        </el-card>
      </el-col>
    </el-row>
  </PageContainer>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：个人中心组件。
 *
 * 初学者先看这里：
 *   canEdit 由 user store 的权限码算出来：
 *     有 system:user:update 权限（或权限是 *）→ 可以改资料；
 *     否则只能看。
 *   这样"能不能改"这件事完全由后端下发的权限码决定，前端不做任何硬编码判断。
 *
 * 用到的 API / 关键概念：
 *   - PUT /api/users/{id}：修改用户（契约里不含密码字段）。
 */
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { ElMessage, type FormInstance, type FormRules } from 'element-plus'
import PageContainer from '@/components/PageContainer.vue'
import { getUser, updateUser } from '@/api/user'
import { useUserStore } from '@/store'
import type { SysUser } from '@/types/api'

interface ProfileForm {
  nickname: string
  email: string
  phone: string
}

const userStore = useUserStore()

const formRef = ref<FormInstance>()
const submitting = ref(false)

/**
 * 用户详情（完整的 SysUser）。
 * 做什么：调 GET /api/users/{id} 拿到邮箱、手机号等完整字段。
 * 为什么：契约里 GET /auth/profile 返回的 user 只有
 *      id/username/nickname/avatar/deptId/deptName 这几个字段，没有邮箱和手机，
 *      而"修改资料"接口需要这两个字段，所以这里再查一次详情。
 */
const detail = ref<SysUser | null>(null)

const form = reactive<ProfileForm>({ nickname: '', email: '', phone: '' })

const rules: FormRules = {
  nickname: [{ required: true, message: '请输入昵称', trigger: 'blur' }],
  email: [{ type: 'email', message: '邮箱格式不正确', trigger: 'blur' }]
}

/** 头像占位文字 */
const avatarText = computed(() => {
  const name = userStore.user?.nickname || userStore.user?.username || '?'
  return name.charAt(0)
})

/**
 * 是否可以编辑资料。
 * 做什么：既要后端给了 system:user:update 权限，也要能查到用户详情（否则邮箱/手机是空的）。
 */
const canEdit = computed(
  () => userStore.hasPermission('system:user:update') && detail.value !== null
)

/** 用户资料变化时同步到表单 */
watch(
  () => userStore.user,
  (user) => {
    form.nickname = user?.nickname ?? ''
    form.email = detail.value?.email ?? ''
    form.phone = detail.value?.phone ?? ''
  },
  { immediate: true, deep: true }
)

/** 加载用户详情（需要 system:user:list 权限，没有就只显示基础信息） */
async function loadDetail(): Promise<void> {
  const user = userStore.user
  if (!user) return
  if (!userStore.hasPermission('system:user:list')) return

  try {
    const data = await getUser(user.id)
    detail.value = data
    form.email = data.email ?? ''
    form.phone = data.phone ?? ''
  } catch {
    detail.value = null
  }
}

/** 保存资料 */
async function handleSave(): Promise<void> {
  const user = userStore.user
  const current = detail.value
  if (!user || !current) return
  if (!formRef.value) return

  const valid = await formRef.value.validate().catch(() => false)
  if (!valid) return

  submitting.value = true
  try {
    await updateUser(user.id, {
      nickname: form.nickname,
      email: form.email,
      phone: form.phone,
      deptId: current.deptId,
      status: current.status,
      remark: current.remark
    })
    ElMessage.success('保存成功')
    await userStore.fetchProfile()
    await loadDetail()
  } catch {
    // 错误提示由 axios 拦截器统一弹出
  } finally {
    submitting.value = false
  }
}

onMounted(loadDetail)
</script>

<style scoped>
.profile-header {
  text-align: center;
}

.profile-header__name {
  margin: 12px 0 4px;
}
</style>
