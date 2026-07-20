<template>
  <n-space vertical :size="16">
    <n-card size="small">
      <n-tabs type="line" :value="activeTab" @update:value="(v: string) => activeTab = v">
        <!-- ============ 成员维护 ============ -->
        <n-tab-pane name="members" tab="团队成员">
          <n-space justify="space-between" style="margin-bottom: 12px">
            <n-text depth="3">维护团队成员（姓名/花名/部门/邮箱）。提交作者按 user_name 自动匹配团队。</n-text>
            <n-button type="primary" size="small" @click="openAddMember">
              <template #icon><n-icon><AddOutline /></n-icon></template>添加成员
            </n-button>
          </n-space>
          <n-data-table
            :single-line="false"
            :columns="memberColumns"
            :data="members"
            :row-key="(row: Member) => row.id"
            :loading="loadingMembers"
            size="small"
            :max-height="500"
            virtual-scroll
            :pagination="{ pageSize: 20 }"
          />
        </n-tab-pane>

        <!-- ============ 团队默认负责人 ============ -->
        <n-tab-pane name="defaults" tab="团队默认负责人">
          <n-space justify="space-between" style="margin-bottom: 12px">
            <n-text depth="3">为每个团队设置默认负责人；扫描结束后自动按此分配泄露发现。</n-text>
            <n-button size="small" quaternary @click="loadTeamDefaults">
              <template #icon><n-icon><RefreshOutline /></n-icon></template>刷新
            </n-button>
          </n-space>
          <n-data-table
            :single-line="false"
            :columns="defaultColumns"
            :data="teamDefaults"
            :row-key="(row: TeamDefaultRow) => row.team_name"
            size="small"
            :max-height="500"
            virtual-scroll
          />
        </n-tab-pane>
      </n-tabs>
    </n-card>

    <!-- 成员编辑弹窗（新增/编辑共用） -->
    <n-modal v-model:show="showMemberDialog" preset="card" :title="memberDialogTitle" style="width: 480px; max-width: 92vw">
      <n-form label-placement="left" label-width="80" :model="memberForm" :show-feedback="false">
        <n-form-item label="用户名" required>
          <n-input v-model:value="memberForm.user_name" placeholder="提交账号名（git author），唯一" />
        </n-form-item>
        <n-form-item label="花名" required>
          <n-input v-model:value="memberForm.nick_name" placeholder="显示名" />
        </n-form-item>
        <n-form-item label="部门" required>
          <n-input v-model:value="memberForm.dept_name" placeholder="团队/部门名（如 Engineering）" />
        </n-form-item>
        <n-form-item label="邮箱">
          <n-input v-model:value="memberForm.email" placeholder="可选" />
        </n-form-item>
      </n-form>
      <template #action>
        <n-space>
          <n-button @click="showMemberDialog = false">取消</n-button>
          <n-button type="primary" :loading="savingMember" @click="submitMember">保存</n-button>
        </n-space>
      </template>
    </n-modal>
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onActivated, h } from 'vue'
import {
  NSpace, NCard, NTabs, NTabPane, NDataTable, NButton, NIcon, NText, NInput, NForm, NFormItem,
  NModal, NTag, NSelect, NPopconfirm, useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { AddOutline, RefreshOutline, CreateOutline, TrashOutline } from '@vicons/ionicons5'
import { invoke } from '@tauri-apps/api/core'

// 显式声明组件名，供 keep-alive 稳定匹配。
defineOptions({ name: 'Team' })

const msg = useMessage()

// ============ 成员 ============
interface Member {
  id: number
  user_name: string
  nick_name: string
  dept_name: string
  email: string
}
const members = ref<Member[]>([])
const loadingMembers = ref(false)
const showMemberDialog = ref(false)
const savingMember = ref(false)
// editId=null 表示新增，否则编辑该 id。
const editingMemberId = ref<number | null>(null)
const memberForm = ref({ user_name: '', nick_name: '', dept_name: '', email: '' })

const memberDialogTitle = computed(() => (editingMemberId.value === null ? '添加团队成员' : '编辑团队成员'))

// 成员下拉（按部门分组），供「团队默认负责人」编辑用。
const memberSelectOptions = computed(() => {
  const groups: Record<string, Array<{ label: string; value: number }>> = {}
  for (const m of members.value) {
    if (!groups[m.dept_name]) groups[m.dept_name] = []
    groups[m.dept_name].push({ label: `${m.nick_name}（${m.user_name}）`, value: m.id })
  }
  return Object.entries(groups)
    .sort(([a], [b]) => a.localeCompare(b, 'zh-CN'))
    .map(([dept, list]) => ({ type: 'group' as const, label: dept, key: dept, children: list }))
})

const memberColumns: DataTableColumns<Member> = [
  { title: 'ID', key: 'id', width: 60, align: 'right' },
  { title: '用户名', key: 'user_name', width: 140, ellipsis: { tooltip: true } },
  { title: '花名', key: 'nick_name', width: 160, ellipsis: { tooltip: true } },
  { title: '部门', key: 'dept_name', width: 160, render: (row) => h(NTag, { size: 'small', type: 'info', bordered: false }, () => row.dept_name) },
  { title: '邮箱', key: 'email', ellipsis: { tooltip: true }, render: (row) => row.email ? h(NText, { code: true }, () => row.email) : h(NText, { depth: 3 }, () => '-') },
  {
    title: '操作', key: 'actions', width: 130, align: 'center',
    render: (row) => h(NSpace, { size: 4, justify: 'center' }, () => [
      h(NButton, { size: 'tiny', type: 'primary', ghost: true, onClick: () => openEditMember(row) }, { icon: () => h(NIcon, null, () => h(CreateOutline)), default: () => '编辑' }),
      h(NPopconfirm, { onPositiveClick: () => deleteMember(row) }, {
        trigger: () => h(NButton, { size: 'tiny', type: 'error', ghost: true }, { icon: () => h(NIcon, null, () => h(TrashOutline)), default: () => '删除' }),
        default: () => `确认删除「${row.nick_name}」？若其已被分配任务或为默认负责人，需先解除关联。`,
      }),
    ]),
  },
]

async function loadMembers() {
  loadingMembers.value = true
  try {
    members.value = await invoke<Member[]>('list_team_members_with_email')
  } catch (e: any) {
    msg.error(e.message || '加载成员失败')
  } finally {
    loadingMembers.value = false
  }
}

function openAddMember() {
  editingMemberId.value = null
  memberForm.value = { user_name: '', nick_name: '', dept_name: '', email: '' }
  showMemberDialog.value = true
}

function openEditMember(row: Member) {
  editingMemberId.value = row.id
  memberForm.value = { user_name: row.user_name, nick_name: row.nick_name, dept_name: row.dept_name, email: row.email }
  showMemberDialog.value = true
}

async function submitMember() {
  const f = memberForm.value
  if (!f.user_name.trim() || !f.nick_name.trim() || !f.dept_name.trim()) {
    msg.warning('用户名、花名、部门均为必填')
    return
  }
  savingMember.value = true
  try {
    if (editingMemberId.value === null) {
      await invoke('add_team_member', {
        userName: f.user_name.trim(),
        nickName: f.nick_name.trim(),
        deptName: f.dept_name.trim(),
        email: f.email.trim() || null,
      })
      msg.success('已添加成员')
    } else {
      await invoke('update_team_member', {
        id: editingMemberId.value,
        userName: f.user_name.trim(),
        nickName: f.nick_name.trim(),
        deptName: f.dept_name.trim(),
        email: f.email.trim() || null,
      })
      msg.success('已更新成员')
    }
    showMemberDialog.value = false
    await loadMembers()
  } catch (e: any) {
    msg.error(e.message || e || '保存失败')
  } finally {
    savingMember.value = false
  }
}

async function deleteMember(row: Member) {
  try {
    await invoke('delete_team_member', { id: row.id })
    msg.success(`已删除「${row.nick_name}」`)
    await loadMembers()
  } catch (e: any) {
    msg.error(e.message || e || '删除失败')
  }
}

// ============ 团队默认负责人 ============
interface TeamDefaultRow {
  team_name: string
  assignee_id: number | null
  assignee_name: string | null
  assignee_email: string | null
  note: string
}
const teamDefaults = ref<TeamDefaultRow[]>([])
const editingTeam = ref<string | null>(null)
const editingAssignee = ref<number | null>(null)

const defaultColumns: DataTableColumns<TeamDefaultRow> = [
  { title: '团队', key: 'team_name', width: 200 },
  {
    title: '默认负责人', key: 'assignee_name', width: 240,
    render: (row) => {
      if (editingTeam.value === row.team_name) {
        return h(NSelect, {
          value: editingAssignee.value,
          options: memberSelectOptions.value,
          filterable: true,
          placeholder: '选择成员',
          style: 'width: 220px',
          onUpdateValue: (v: number) => { editingAssignee.value = v },
        })
      }
      return row.assignee_name
        ? h(NTag, { size: 'small', type: 'success', bordered: false }, () => `${row.assignee_name} (${row.assignee_email || '-'})`)
        : h(NTag, { size: 'small', type: 'error', bordered: false }, () => '未配置')
    },
  },
  { title: '备注', key: 'note', ellipsis: true },
  {
    title: '操作', key: 'actions', width: 160,
    render: (row) => h(NSpace, { size: 4 }, () => {
      const btns: any[] = []
      if (editingTeam.value === row.team_name) {
        btns.push(
          h(NButton, {
            size: 'tiny', type: 'primary', disabled: !editingAssignee.value,
            onClick: () => saveTeamDefault(row.team_name),
          }, () => '保存'),
          h(NButton, {
            size: 'tiny', onClick: () => { editingTeam.value = null; editingAssignee.value = null },
          }, () => '取消'),
        )
      } else {
        btns.push(
          h(NButton, {
            size: 'tiny', type: 'primary',
            onClick: () => { editingTeam.value = row.team_name; editingAssignee.value = row.assignee_id },
          }, () => '修改'),
        )
        if (row.assignee_id) {
          btns.push(
            h(NPopconfirm, { onPositiveClick: () => removeTeamDefault(row.team_name) }, {
              trigger: () => h(NButton, { size: 'tiny', type: 'error' }, () => '删除'),
              default: () => `确认删除「${row.team_name}」的默认负责人？`,
            }),
          )
        }
      }
      return btns
    }),
  },
]

async function loadTeamDefaults() {
  try {
    const data: any[] = await invoke('list_team_defaults')
    const rows: TeamDefaultRow[] = data.map((d: any) => ({
      team_name: d.team_name,
      assignee_id: d.assignee_id,
      assignee_name: d.assignee_name,
      assignee_email: d.assignee_email,
      note: d.note || '',
    }))
    teamDefaults.value = rows
  } catch (e: any) {
    msg.error(e.message || '加载团队默认配置失败')
  }
}

async function saveTeamDefault(teamName: string) {
  if (!editingAssignee.value) { msg.warning('请选择成员'); return }
  try {
    await invoke('upsert_team_default', { teamName, assigneeId: editingAssignee.value, note: '' })
    msg.success(`已更新「${teamName}」默认负责人`)
    editingTeam.value = null
    editingAssignee.value = null
    await loadTeamDefaults()
  } catch (e: any) {
    msg.error(e.message || '保存失败')
  }
}

async function removeTeamDefault(teamName: string) {
  try {
    await invoke('delete_team_default', { teamName })
    msg.success(`已删除「${teamName}」默认负责人`)
    await loadTeamDefaults()
  } catch (e: any) {
    msg.error(e.message || '删除失败')
  }
}

const activeTab = ref<'members' | 'defaults'>('members')

onMounted(() => { loadMembers(); loadTeamDefaults() })
// keep-alive 缓存，切回时刷新（成员可能在别处变化）。
onActivated(() => { loadMembers(); loadTeamDefaults() })
</script>
