<template>
  <n-space vertical :size="16">
    <n-card title="系统设置" size="small">
      <n-form label-placement="left" label-width="140" :model="settings">
        <n-form-item label="扫描工作区">
          <n-input v-model:value="settings.scan_workspace" />
        </n-form-item>
        <n-form-item label="报告输出目录">
          <n-input v-model:value="settings.report_dir" />
        </n-form-item>
        <n-form-item label="SonarQube 路径">
          <n-input v-model:value="settings.sonar_scanner" />
        </n-form-item>
        <n-form-item label="Gitleaks 路径">
          <n-input v-model:value="settings.gitleaks_path" />
        </n-form-item>
        <n-form-item label="并发数">
          <n-input-number v-model:value="settings.concurrency" :min="1" :max="16" />
        </n-form-item>
        <n-form-item label="默认扫描模式">
          <n-select v-model:value="settings.default_mode" :options="modeOptions" filterable />
        </n-form-item>
        <n-form-item>
          <n-button type="primary" @click="saveSettings" size="small">
            <template #icon><n-icon><SaveOutline /></n-icon></template>保存设置
          </n-button>
        </n-form-item>
      </n-form>
    </n-card>

    <n-card title="AI 模型配置（用于预分析）" size="small">
      <n-form label-placement="left" label-width="160" :model="aiSettings">
        <n-form-item label="API 端点">
          <n-input v-model:value="aiSettings.ai_api_base_url" placeholder="https://api.groq.com/openai/v1" />
        </n-form-item>
        <n-form-item label="模型名称">
          <n-input v-model:value="aiSettings.ai_model" placeholder="llama-3.3-70b-versatile" />
        </n-form-item>
        <n-form-item label="API Key">
          <n-input v-model:value="aiSettings.ai_api_key" placeholder="sk-..." show-password-on="click" type="password" />
        </n-form-item>
        <n-form-item label="绕过系统代理">
          <n-switch v-model:value="aiSettings.ai_no_proxy" />
          <n-text depth="3" style="margin-left: 12px">内网网关建议开启，避免被外网代理拦截导致超时</n-text>
        </n-form-item>
        <n-form-item>
          <n-space>
            <n-button type="primary" @click="saveAiSettings" size="small">
              <template #icon><n-icon><SaveOutline /></n-icon></template>保存
            </n-button>
            <n-button @click="testAiConnection" :loading="testingAi" size="small">
              测试连接
            </n-button>
          </n-space>
        </n-form-item>
        <n-form-item v-if="aiTestResult">
          <n-text :type="aiTestOk ? 'success' : 'error'">{{ aiTestResult }}</n-text>
        </n-form-item>
      </n-form>
    </n-card>

    <n-card title=".env 配置" size="small">
      <template #header-extra>
        <n-button size="small" @click="loadEnv">
          <template #icon><n-icon><RefreshOutline /></n-icon></template>重新加载
        </n-button>
      </template>

      <n-data-table :single-line="false" :columns="envColumns" :data="envVars" size="small" />
      <n-space style="margin-top: 12px">
        <n-input v-model:value="newEnvKey" placeholder="KEY" style="width: 160px" />
        <n-input v-model:value="newEnvValue" placeholder="VALUE" style="width: 300px" show-password-on="click" type="password" />
        <n-button type="primary" size="small" @click="addEnvVar">添加</n-button>
      </n-space>
    </n-card>

    <n-card title="示例数据" size="small">
      <n-space align="center">
        <n-button type="primary" size="small" @click="loadDemoData" :loading="loadingDemo">
          <template #icon><n-icon><DownloadOutline /></n-icon></template>加载示例数据
        </n-button>
        <n-text depth="3">
          向空数据库注入示例项目、扫描批次与约 40 条泄露发现（覆盖各严重度、误报、AI 预测、团队分配），便于快速体验各页面。仅对无 findings 的数据库生效，绝不覆盖真实数据。
        </n-text>
      </n-space>
    </n-card>

    <n-card title="团队默认成员配置" size="small">
      <template #header-extra>
        <n-button size="small" @click="loadTeamDefaults">
          <template #icon><n-icon><RefreshOutline /></n-icon></template>重新加载
        </n-button>
      </template>

      <n-data-table :single-line="false" :columns="teamDefaultColumns" :data="teamDefaults" size="small" />
    </n-card>
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  NSpace, NCard, NForm, NFormItem, NInput, NInputNumber,
  NSelect, NButton, NDataTable, NText, NIcon, useMessage, NTag, NPopconfirm, NSwitch,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { SaveOutline, RefreshOutline, DownloadOutline } from '@vicons/ionicons5'

const msg = useMessage()

const loadingDemo = ref(false)

async function loadDemoData() {
  loadingDemo.value = true
  try {
    const result = await invoke<{ projects: number; batches: number; findings: number }>('load_demo_data')
    msg.success(`已加载示例数据：${result.projects} 个项目、${result.batches} 个批次、${result.findings} 条发现。请刷新各页面查看。`)
  } catch (err: any) {
    msg.error(`加载失败：${err}`)
  } finally {
    loadingDemo.value = false
  }
}

const aiSettings = ref({
  ai_api_base_url: '',
  ai_model: '',
  ai_api_key: '',
  ai_no_proxy: true,
})
const testingAi = ref(false)
const aiTestResult = ref('')
const aiTestOk = ref(false)

const settings = ref({
  scan_workspace: '',
  report_dir: '',
  sonar_scanner: '',
  gitleaks_path: 'gitleaks',
  concurrency: 4,
  default_mode: 'full',
})

const modeOptions = [
  { label: '全量扫描 (git history)', value: 'full' },
  { label: '快速扫描 (--no-git)', value: 'no-git' },
]

const envVars = ref<{ key: string; value: string; sensitive: boolean }[]>([])
const newEnvKey = ref('')
const newEnvValue = ref('')

const SENSITIVE_KEYS = ['TOKEN', 'PASS', 'SECRET', 'KEY', 'PASSWORD']

interface TeamDefaultRow {
  team_name: string
  assignee_id: number | null
  assignee_name: string | null
  assignee_email: string | null
  note: string
}

const teamDefaults = ref<TeamDefaultRow[]>([])
const allMembers = ref<{ id: number; nick_name: string; user_name: string; dept_name: string }[]>([])
const editingTeam = ref<string | null>(null)
const editingAssignee = ref<number | null>(null)

const memberSelectOptions = computed(() => {
  const groups: Record<string, Array<{ label: string; value: number }>> = {}
  for (const m of allMembers.value) {
    if (!groups[m.dept_name]) groups[m.dept_name] = []
    groups[m.dept_name].push({ label: `${m.nick_name}（${m.user_name}）`, value: m.id })
  }
  return Object.entries(groups)
    .sort(([a], [b]) => a.localeCompare(b, 'zh-CN'))
    .map(([dept, members]) => ({ type: 'group' as const, label: dept, key: dept, children: members }))
})

const teamDefaultColumns: DataTableColumns<TeamDefaultRow> = [
  { title: '团队', key: 'team_name', width: 180 },
  {
    title: '默认成员', key: 'assignee_name', width: 200,
    render: (row) => {
      if (editingTeam.value === row.team_name) {
        return h(NSelect, {
          value: editingAssignee.value,
          options: memberSelectOptions.value,
          filterable: true,
          placeholder: '选择成员',
          style: 'width: 180px',
          onUpdateValue: (v: number) => { editingAssignee.value = v },
        })
      }
      return row.assignee_name
        ? h(NTag, { size: 'small', type: 'success' }, () => `${row.assignee_name} (${row.assignee_email || '-'})`)
        : h(NTag, { size: 'small', type: 'error' }, () => '未配置')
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
            h(NPopconfirm, {
              onPositiveClick: () => removeTeamDefault(row.team_name),
            }, {
              trigger: () => h(NButton, { size: 'tiny', type: 'error' }, () => '删除'),
              default: () => `确认删除「${row.team_name}」的默认成员配置？`,
            }),
          )
        }
      }
      return btns
    }),
  },
]

const envColumns: DataTableColumns<any> = [
  { title: 'KEY', key: 'key', width: 180, render: (row) => h(NText, { code: true }, () => row.key) },
  {
    title: 'VALUE', key: 'value', ellipsis: true,
    render: (row) => row.sensitive ? h(NText, { code: true }, () => '••••••') : h(NText, { code: true }, () => row.value),
  },
  {
    title: '操作', key: 'actions', width: 60,
    render: (row) => h(NButton, { text: true, type: 'error', size: 'small', onClick: () => removeEnvVar(row.key) }, () => '删除'),
  },
]

async function fetchSettings() {
  try {
    const s: any = await invoke('get_settings')
    if (s) Object.assign(settings.value, s)
  } catch {}
}

async function fetchAiSettings() {
  try {
    const s: any = await invoke('get_settings')
    if (!s) return
    if (s.ai_api_base_url) aiSettings.value.ai_api_base_url = s.ai_api_base_url
    if (s.ai_model) aiSettings.value.ai_model = s.ai_model
    if (s.ai_api_key) aiSettings.value.ai_api_key = s.ai_api_key
    aiSettings.value.ai_no_proxy = s.ai_no_proxy !== 'false' && s.ai_no_proxy !== false
  } catch {}
}

async function saveAiSettings() {
  try {
    await invoke('save_settings', {
      settings: {
        ai_api_base_url: aiSettings.value.ai_api_base_url,
        ai_model: aiSettings.value.ai_model,
        ai_api_key: aiSettings.value.ai_api_key,
        ai_no_proxy: aiSettings.value.ai_no_proxy,
      }
    })
    msg.success('AI 配置已保存')
  } catch (e: any) {
    msg.error('保存失败: ' + (e.message || e))
  }
}

async function testAiConnection() {
  if (!aiSettings.value.ai_api_base_url || !aiSettings.value.ai_api_key) {
    aiTestResult.value = '请先填写 API 端点和 API Key'
    aiTestOk.value = false
    return
  }
  testingAi.value = true
  aiTestResult.value = ''
  try {
    // 先保存配置，确保后端读到最新值（端点/Key/代理开关）
    await invoke('save_settings', {
      settings: {
        ai_api_base_url: aiSettings.value.ai_api_base_url,
        ai_model: aiSettings.value.ai_model,
        ai_api_key: aiSettings.value.ai_api_key,
        ai_no_proxy: aiSettings.value.ai_no_proxy,
      }
    })
    const result: any = await invoke('test_ai_connection')
    const list = (result.models || []) as string[]
    const shown = list.slice(0, 5).join(', ')
    aiTestResult.value = `连接成功，可用模型 ${result.count} 个` + (shown ? `（${shown}${result.count > 5 ? ' …' : ''}）` : '')
    aiTestOk.value = true
  } catch (e: any) {
    aiTestResult.value = '连接失败: ' + (e.message || String(e))
    aiTestOk.value = false
  } finally {
    testingAi.value = false
  }
}

async function saveSettings() {
  await invoke('save_settings', { settings: settings.value })
  msg.success('设置已保存')
}

async function loadEnv() {
  const data: Record<string, string> = await invoke('load_env_file')
  envVars.value = Object.entries(data).map(([key, value]) => ({
    key,
    value,
    sensitive: SENSITIVE_KEYS.some(s => key.toUpperCase().includes(s)),
  }))
}

async function addEnvVar() {
  if (!newEnvKey.value) { msg.warning('KEY 不能为空'); return }
  await invoke('save_env_var', { key: newEnvKey.value, value: newEnvValue.value })
  msg.success('已添加')
  newEnvKey.value = ''
  newEnvValue.value = ''
  await loadEnv()
}

async function removeEnvVar(key: string) {
  await invoke('delete_env_var', { key })
  await loadEnv()
}

async function loadTeamDefaults() {
  try {
    const data: any[] = await invoke('list_team_defaults')
    const knownTeams = ['Engineering', 'Engineering', 'Engineering', 'Engineering']
    const existing = new Set(data.map((d: any) => d.team_name))
    const rows: TeamDefaultRow[] = data.map((d: any) => ({
      team_name: d.team_name,
      assignee_id: d.assignee_id,
      assignee_name: d.assignee_name,
      assignee_email: d.assignee_email,
      note: d.note || '',
    }))
    for (const t of knownTeams) {
      if (!existing.has(t)) {
        rows.push({ team_name: t, assignee_id: null, assignee_name: null, assignee_email: null, note: '' })
      }
    }
    rows.sort((a, b) => knownTeams.indexOf(a.team_name) - knownTeams.indexOf(b.team_name))
    teamDefaults.value = rows
  } catch (e: any) {
    msg.error(e.message || '加载团队默认配置失败')
  }
}

async function loadMembers() {
  try {
    allMembers.value = await invoke('list_team_members_with_email')
  } catch {}
}

async function saveTeamDefault(teamName: string) {
  if (!editingAssignee.value) { msg.warning('请选择成员'); return }
  try {
    await invoke('upsert_team_default', { teamName, assigneeId: editingAssignee.value, note: '' })
    msg.success(`已更新「${teamName}」默认成员`)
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
    msg.success(`已删除「${teamName}」默认成员`)
    await loadTeamDefaults()
  } catch (e: any) {
    msg.error(e.message || '删除失败')
  }
}

onMounted(() => { fetchSettings(); fetchAiSettings(); loadEnv(); loadTeamDefaults(); loadMembers() })
</script>
