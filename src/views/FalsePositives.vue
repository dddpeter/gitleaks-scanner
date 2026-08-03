<template>
  <n-space vertical :size="16">
    <n-tabs type="line" animated>
    <n-tab-pane name="rules" tab="误报规则管理">
    <n-card title="误报规则管理" size="small">
      <template #header-extra>
        <n-space>
          <n-button size="small" type="primary" @click="openAddModal">
            <template #icon><n-icon><AddOutline /></n-icon></template>添加规则
          </n-button>
          <n-button size="small" type="warning" @click="handleReapply" :loading="reapplying">
            <template #icon><n-icon><RefreshOutline /></n-icon></template>重新应用所有规则
          </n-button>
          <n-button size="small" type="info" @click="importXlsx" :loading="importing">
            <template #icon><n-icon><CloudUploadOutline /></n-icon></template>导入误报清单(Excel)
          </n-button>
        </n-space>
      </template>
      <n-text depth="3" style="margin-bottom: 8px; display: block">
        共 {{ rules.length }} 条规则（内置 {{ builtinCount }} 条，自定义 {{ rules.length - builtinCount }} 条）
      </n-text>
    </n-card>

    <n-card size="small">
      <n-data-table :single-line="false"
        :columns="columns"
        :data="rules"
        :row-key="(row: any) => row.id"
        :loading="loading"
        size="small"
        :max-height="400"
        virtual-scroll
      />
    </n-card>
    </n-tab-pane>
    <n-tab-pane name="auto" :tab="`主动发现 (${autoFp.length})`">
      <n-card size="small">
        <n-data-table :single-line="false" :columns="fpColumns" :data="autoFp" :loading="fpLoading" size="small" :max-height="500" virtual-scroll :pagination="{ pageSize: 50 }" />
      </n-card>
    </n-tab-pane>
    <n-tab-pane name="manual" :tab="`手动标记 (${manualFp.length})`">
      <n-card size="small">
        <n-data-table :single-line="false" :columns="fpColumns" :data="manualFp" :loading="fpLoading" size="small" :max-height="500" virtual-scroll :pagination="{ pageSize: 50 }" />
      </n-card>
    </n-tab-pane>
    </n-tabs>

    <!-- 添加/编辑规则弹窗 -->
    <n-modal v-model:show="showModal" preset="card" :title="editingRule ? '编辑误报规则' : '添加误报规则'" style="max-width: 650px">
      <n-form label-placement="left" label-width="80" :model="form">
        <n-form-item label="规则名称" required>
          <n-input v-model:value="form.name" placeholder="如: Django Session Hash" :disabled="!!editingRule" />
        </n-form-item>
        <n-form-item label="匹配模式" required>
          <n-input v-model:value="form.pattern" placeholder="正则表达式，如: _auth_user_hash" />
        </n-form-item>
        <n-form-item label="严重性">
          <n-select v-model:value="form.severity" :options="severityOptions" filterable />
        </n-form-item>
        <n-form-item label="描述">
          <n-input v-model:value="form.description" type="textarea" placeholder="规则说明" />
        </n-form-item>
        <n-form-item label="测试规则">
          <n-space vertical :size="8" style="width: 100%">
            <n-input
              v-model:value="testInput"
              type="textarea"
              :autosize="{ minRows: 2, maxRows: 4 }"
              placeholder="输入测试文本，实时验证规则是否匹配"
            />
            <n-space align="center" :size="8">
              <n-button size="small" @click="handleTestRule">
                <template #icon><n-icon><FlaskOutline /></n-icon></template>测试
              </n-button>
              <n-tag v-if="testResult === true" type="success" size="small">
                <template #icon><n-icon :size="14"><CheckmarkCircleOutline /></n-icon></template>匹配成功
              </n-tag>
              <n-tag v-else-if="testResult === false" type="error" size="small">
                <template #icon><n-icon :size="14"><CloseCircleOutline /></n-icon></template>不匹配
              </n-tag>
              <n-tag v-else-if="testError" type="warning" size="small">
                <template #icon><n-icon :size="14"><AlertCircleOutline /></n-icon></template>{{ testError }}
              </n-tag>
            </n-space>
          </n-space>
        </n-form-item>
      </n-form>
      <template #action>
        <n-space>
          <n-button @click="showModal = false">取消</n-button>
          <n-button type="primary" :disabled="!form.name || !form.pattern" @click="handleSave">
            {{ editingRule ? '保存修改' : '确认添加' }}
          </n-button>
        </n-space>
      </template>
    </n-modal>

    <!-- 未匹配条目弹窗 -->
    <n-modal v-model:show="showUnmatchedModal" preset="card"
      title="未匹配条目明细（数据库中未找到对应 finding）"
      style="max-width: 920px">
      <n-text depth="3" style="margin-bottom: 8px; display: block">
        共 {{ unmatchedRows.length }} 条 Excel 条目未能匹配到数据库中的 finding。这些条目未被写入，可能是对应仓库尚未扫描，或文件路径/行号已有变动。
      </n-text>
      <n-data-table :columns="unmatchedColumns" :data="unmatchedRows" size="small"
        :max-height="420" virtual-scroll :pagination="{ pageSize: 20 }" />
      <template #action>
        <n-space>
          <n-button @click="showUnmatchedModal = false">关闭</n-button>
        </n-space>
      </template>
    </n-modal>
  </n-space>
</template>

<script setup lang="ts">
// 显式声明组件名，确保 App.vue 中 keep-alive 的 :include="['FalsePositives']" 能稳定匹配。
defineOptions({ name: 'FalsePositives' })
import { ref, computed, onMounted, onActivated, h } from 'vue'
import {
  NCard, NSpace, NDataTable, NModal, NForm, NFormItem,
  NInput, NSelect, NTag, NButton, NText, NIcon, NTabs, NTabPane,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { invoke } from '@tauri-apps/api/core'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { AddOutline, RefreshOutline, FlaskOutline, CheckmarkCircleOutline, CloseCircleOutline, AlertCircleOutline, CloudUploadOutline } from '@vicons/ionicons5'

interface FpRule {
  id: number
  name: string
  pattern: string
  description: string
  severity: string
  is_enabled: number
  is_builtin: number
  created_at: string
}

const rules = ref<FpRule[]>([])
const loading = ref(false)
const reapplying = ref(false)

interface FpFinding {
  id: number
  rule_id: string
  file_path: string
  project_name: string
  fp_rule: string
  created_at: string
}
const fpFindings = ref<FpFinding[]>([])
const fpLoading = ref(false)
const autoFp = computed(() => fpFindings.value.filter(f => f.fp_rule && f.fp_rule.trim()))
const manualFp = computed(() => fpFindings.value.filter(f => !f.fp_rule || !f.fp_rule.trim()))
const fpColumns: DataTableColumns<FpFinding> = [
  { title: '规则', key: 'rule_id', width: 160, ellipsis: { tooltip: true } },
  { title: '文件', key: 'file_path', width: 300, ellipsis: { tooltip: true } },
  { title: '项目', key: 'project_name', width: 150, ellipsis: { tooltip: true } },
  {
    title: '来源', key: 'fp_rule', width: 150,
    render: (row: FpFinding) => row.fp_rule
      ? h(NTag, { type: 'info', size: 'small' }, () => row.fp_rule)
      : h(NTag, { type: 'warning', size: 'small' }, () => '手动标记'),
  },
  { title: '时间', key: 'created_at', width: 170 },
]
async function loadFpFindings() {
  fpLoading.value = true
  try {
    const res = await invoke<{ data: FpFinding[]; total: number }>('get_findings', {
      page: 1, pageSize: 10000, severity: null, projectId: null, ruleId: null,
      status: 'false_positive', keyword: null, batchId: null,
    })
    fpFindings.value = res.data || []
  } finally {
    fpLoading.value = false
  }
}
const showModal = ref(false)
const editingRule = ref<FpRule | null>(null)
const form = ref({ name: '', pattern: '', description: '', severity: 'ignore' })
const testInput = ref('')
const testResult = ref<boolean | null>(null)
const testError = ref('')

const builtinCount = computed(() => rules.value.filter(r => r.is_builtin).length)

const severityOptions = [
  { label: 'ignore — 完全忽略', value: 'ignore' },
  { label: 'info — 标记为信息', value: 'info' },
]

const columns: DataTableColumns<FpRule> = [
  { title: 'ID', key: 'id', width: 50 },
  { title: '名称', key: 'name', width: 180 },
  { title: '匹配模式', key: 'pattern', width: 260, ellipsis: { tooltip: true } },
  { title: '描述', key: 'description', width: 200, ellipsis: { tooltip: true } },
  {
    title: '严重性', key: 'severity', width: 80,
    render: (row: FpRule) => h(NTag, { type: row.severity === 'info' ? 'info' : 'default', size: 'small' }, () => row.severity)
  },
  {
    title: '启用', key: 'is_enabled', width: 70,
    render: (row: FpRule) => h(NTag, { type: row.is_enabled ? 'success' : 'default', size: 'small' }, () => row.is_enabled ? '启用' : '禁用')
  },
  {
    title: '内置', key: 'is_builtin', width: 60,
    render: (row: FpRule) => h(NTag, { type: row.is_builtin ? 'info' : 'default', size: 'small' }, () => row.is_builtin ? '是' : '否')
  },
  {
    title: '操作', key: 'actions', width: 160,
    render: (row: FpRule) => h(NSpace, { size: 4 }, () => [
      h(NButton, { size: 'small', onClick: () => handleToggle(row) }, () => row.is_enabled ? '禁用' : '启用'),
      h(NButton, { size: 'small', onClick: () => openEditModal(row) }, () => '编辑'),
      !row.is_builtin ? h(NButton, { size: 'small', type: 'error', onClick: () => handleDelete(row.id) }, () => '删除') : null,
    ])
  },
]

function openAddModal() {
  editingRule.value = null
  form.value = { name: '', pattern: '', description: '', severity: 'ignore' }
  testInput.value = ''
  testResult.value = null
  testError.value = ''
  showModal.value = true
}

function openEditModal(rule: FpRule) {
  editingRule.value = rule
  form.value = { name: rule.name, pattern: rule.pattern, description: rule.description, severity: rule.severity }
  testInput.value = ''
  testResult.value = null
  testError.value = ''
  showModal.value = true
}

function handleTestRule() {
  testResult.value = null
  testError.value = ''
  if (!form.value.pattern || !testInput.value) {
    testError.value = '请输入匹配模式和测试文本'
    return
  }
  try {
    const regex = new RegExp(form.value.pattern, 'i')
    testResult.value = regex.test(testInput.value)
  } catch (e: any) {
    testError.value = `正则语法错误: ${e.message}`
  }
}

async function loadRules() {
  loading.value = true
  try {
    const data = await invoke<FpRule[]>('get_fp_rules')
    rules.value = data
  } finally {
    loading.value = false
  }
}

async function handleSave() {
  if (editingRule.value) {
    await invoke('add_fp_rule', {
      name: form.value.name,
      description: form.value.description,
      pattern: form.value.pattern,
      severity: form.value.severity,
      isBuiltin: editingRule.value.is_builtin,
    })
    window.$message?.success('规则已更新')
  } else {
    await invoke('add_fp_rule', {
      name: form.value.name,
      description: form.value.description,
      pattern: form.value.pattern,
      severity: form.value.severity,
      isBuiltin: 0,
    })
    window.$message?.success('规则已添加')
  }
  showModal.value = false
  await loadRules()
}

async function handleDelete(id: number) {
  await invoke('delete_fp_rule', { id })
  await loadRules()
  window.$message?.success('规则已删除')
}

async function handleToggle(rule: FpRule) {
  const newVal = rule.is_enabled ? 0 : 1
  await invoke('toggle_fp_rule', { id: rule.id, enabled: newVal })
  await loadRules()
}

async function handleReapply() {
  reapplying.value = true
  try {
    const result = await invoke<{ count: number }>('reapply_fp_rules')
    window.$message?.success(`已应用规则，影响 ${result?.count || 0} 条发现`)
    await loadRules()
  } catch (e: any) {
    window.$message?.error(e.message || '操作失败')
  } finally {
    reapplying.value = false
  }
}

// ===== Excel 误报清单导入 =====
interface UnmatchedRow {
  project_name: string
  git_url: string
  rule_id: string
  file_path: string
  start_line: number
  category: string
  reason: string
  miss_reason: string
}
const importing = ref(false)
const showUnmatchedModal = ref(false)
const unmatchedRows = ref<UnmatchedRow[]>([])
const unmatchedColumns: DataTableColumns<UnmatchedRow> = [
  { title: '项目', key: 'project_name', width: 140, ellipsis: { tooltip: true } },
  { title: 'Git仓库', key: 'git_url', width: 240, ellipsis: { tooltip: true } },
  { title: '规则', key: 'rule_id', width: 140, ellipsis: { tooltip: true } },
  { title: '文件路径', key: 'file_path', width: 300, ellipsis: { tooltip: true } },
  { title: '行号', key: 'start_line', width: 70 },
  { title: '判定分类', key: 'category', width: 150, ellipsis: { tooltip: true } },
  { title: '未匹配原因', key: 'miss_reason', width: 200, ellipsis: { tooltip: true } },
]

async function importXlsx() {
  const selected = await openDialog({
    title: '选择误报清单 Excel',
    filters: [
      { name: 'Excel', extensions: ['xlsx', 'xls'] },
    ],
    multiple: false,
  })
  if (!selected) return
  importing.value = true
  try {
    const result = await invoke<{ parsed: number; updated: number; unmatched: UnmatchedRow[] }>(
      'import_false_positives_xlsx',
      { filePath: selected },
    )
    const parsed = result?.parsed ?? 0
    const updated = result?.updated ?? 0
    const unmatched = result?.unmatched ?? []
    if (unmatched.length > 0) {
      window.$message?.warning(
        `解析 ${parsed} 行，已更新 ${updated} 条 finding，其中 ${unmatched.length} 条未匹配`,
      )
      unmatchedRows.value = unmatched
      showUnmatchedModal.value = true
    } else {
      window.$message?.success(`解析 ${parsed} 行，已更新 ${updated} 条 finding`)
    }
    await loadFpFindings()
  } catch (e: any) {
    window.$message?.error(e.message || '导入失败')
  } finally {
    importing.value = false
  }
}

onMounted(() => { loadRules(); loadFpFindings() })

// 被 keep-alive 缓存，再次进入时 onMounted 不触发；用 onActivated 刷新，
// 保证切回本页能看到最新的误报规则与命中（新扫描会产生新发现）。
onActivated(() => { loadRules(); loadFpFindings() })
</script>
