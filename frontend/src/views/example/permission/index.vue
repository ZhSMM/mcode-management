<!--
  在架构中的位置：权限演示页（动态路由：views/example/permission/index）。
  初学者先看这里：
    本页做什么：直观演示 v-permission 指令的效果。
      下面的按钮分别绑定了不同的权限码，
      **当前账号没有对应权限时，按钮会直接消失**（不是变灰，是从 DOM 里移除）。
    关键字段说明：
      权限码就是后端 sys_menu 表里 F（按钮）类型菜单的 permission 字段，
      例如 system:user:create。角色关联了哪些按钮，账号就有哪些权限码。
    想改 X 该动哪里：
      想加演示按钮 → 直接复制一段 <el-button v-permission="...">；
      想看某个权限码是否在当前账号的权限集合里 → 页面下半部分的"我的权限码"列表。
  用到的 API / 关键概念：
    - v-permission 指令（src/directives/permission.ts）；
    - v-role 指令：按角色码控制元素显示。
-->
<template>
  <PageContainer title="权限演示">
    <el-alert
      type="info"
      show-icon
      :closable="false"
      title="下面的按钮带 v-permission 指令：没有对应权限码的按钮会直接从页面上消失。"
      class="mb-12"
    />

    <el-row :gutter="16">
      <el-col :span="12">
        <el-card shadow="never" header="按权限码控制（v-permission）">
          <div class="demo-buttons">
            <el-button v-permission="'system:user:create'" type="primary">新增用户</el-button>
            <el-button v-permission="'system:user:update'" type="success">修改用户</el-button>
            <el-button v-permission="'system:user:delete'" type="danger">删除用户</el-button>
            <el-button v-permission="'system:role:assign'" type="warning">分配角色权限</el-button>
            <el-button v-permission="'system:menu:create'">新增菜单</el-button>
            <el-button v-permission="'system:dict:create'">新增字典</el-button>
            <el-button v-permission="'system:config:create'">新增参数</el-button>
            <el-button v-permission="'system:log:list'">查看操作日志</el-button>
          </div>
          <p class="text-muted mt-12">
            说明：当前账号是
            <el-tag size="small">{{ userStore.isSuperAdmin ? '超级管理员（权限码为 * ）' : '普通角色' }}</el-tag>
          </p>
        </el-card>
      </el-col>

      <el-col :span="12">
        <el-card shadow="never" header="按角色控制（v-role）">
          <div class="demo-buttons">
            <el-button v-role="'admin'" type="primary">只有 admin 角色可见</el-button>
            <el-button v-role="'operator'" type="success">只有 operator 角色可见</el-button>
          </div>
        </el-card>
      </el-col>
    </el-row>

    <el-card class="mt-16" shadow="never" header="我的角色与权限码">
      <el-descriptions :column="1" border>
        <el-descriptions-item label="账号">{{ userStore.user?.username ?? '-' }}</el-descriptions-item>
        <el-descriptions-item label="昵称">{{ userStore.user?.nickname ?? '-' }}</el-descriptions-item>
        <el-descriptions-item label="角色">
          <el-tag v-for="role in userStore.roles" :key="role" size="small" class="ml-8">{{ role }}</el-tag>
          <span v-if="userStore.roles.length === 0" class="text-muted">-</span>
        </el-descriptions-item>
        <el-descriptions-item label="权限码">
          <el-tag
            v-for="code in userStore.permissions"
            :key="code"
            size="small"
            type="info"
            class="ml-8"
          >
            {{ code }}
          </el-tag>
          <span v-if="userStore.permissions.length === 0" class="text-muted">-</span>
        </el-descriptions-item>
      </el-descriptions>
    </el-card>
  </PageContainer>
</template>

<script setup lang="ts">
/**
 * 在架构中的位置：权限演示页组件。
 *
 * 初学者先看这里：
 *   这个页面几乎没有业务逻辑，它的作用是**让你亲眼看到**权限指令的效果：
 *     1. 用 admin 登录 → 所有按钮都在；
 *     2. 用 zhangsan（operator 角色）登录 → 只有它有权限的按钮还在。
 *   这也是验证"后端下发权限码 → 前端按权限码显示按钮"整条链路是否正常的最快办法。
 *
 * 用到的 API / 关键概念：
 *   - v-permission / v-role 自定义指令；
 *   - user store：存放当前用户的角色与权限码。
 */
import { useUserStore } from '@/store'

const userStore = useUserStore()
</script>

<style scoped>
.demo-buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
</style>
