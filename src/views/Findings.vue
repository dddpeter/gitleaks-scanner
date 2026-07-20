<template>
  <n-space vertical :size="16">
    <n-card title="泄露发现" size="small">
      <template #header-extra>
        <n-space>
          <n-button
            type="primary"
            size="small"
            :disabled="!store.selectedRowKeys.length"
            @click="openBatchAssignDialog"
          >
            批量分配 ({{ store.selectedRowKeys.length }})
          </n-button>
          <n-button
            type="error"
            size="small"
            :disabled="!store.selectedRowKeys.length"
            @click="handleBatchFP"
          >
            批量标记误报 ({{ store.selectedRowKeys.length }})
          </n-button>
          <n-button
            type="success"
            size="small"
            @click="handleExportAssignments"
            :loading="exporting"
          >
            导出分配报告
          </n-button>
          <n-button
            type="warning"
            size="small"
            :loading="autoAssigning"
            @click="handleAutoAssign"
          >
            自动分配
          </n-button>
          <n-button
            type="info"
            size="small"
            :loading="reanalyzing"
            @click="handleReanalyze"
          >
            <template #icon><n-icon><Sparkles /></n-icon></template>
            AI 补跑
          </n-button>
          <n-button size="small" @click="store.loadFindings()">
            <template #icon><n-icon><RefreshOutline /></n-icon></template>刷新
          </n-button>
        </n-space>
      </template>
      <n-space :size="12" style="margin-bottom: 12px" wrap>
        <n-select
          v-model:value="store.filterSeverity"
          :options="severityOptions"
          placeholder="严重性"
          clearable
          filterable
          style="width: 120px"
        />
        <n-select
          v-model:value="store.filterStatus"
          :options="statusOptions"
          placeholder="状态"
          clearable
          filterable
          style="width: 120px"
        />
        <n-select
          v-model:value="store.filterProject"
          :options="store.projectOptions"
          placeholder="项目"
          clearable
          filterable
          style="width: 180px"
        />
        <n-select
          v-model:value="store.filterBatchId"
          :options="store.batchOptions"
          placeholder="批次"
          clearable
          filterable
          style="width: 250px"
        />
        <n-select
          v-model:value="store.filterAuthor"
          :options="store.authorOptions"
          placeholder="提交者"
          clearable
          filterable
          style="width: 160px"
        />
        <n-select
          v-model:value="store.filterTeam"
          :options="store.teamOptions"
          placeholder="团队"
          clearable
          filterable
          style="width: 160px"
        />
        <n-input
          v-model:value="store.filterKeyword"
          placeholder="关键词 (Commit/作者/规则/文件/Secret)"
          clearable
          style="width: 250px"
        />
      </n-space>
      <n-space :size="8" style="margin-bottom: 8px">
        <!-- 统计 tag：走与 SeverityBadge 一致的色板（A + C 方案） -->
        <n-tag
          v-for="(count, level) in { HIGH: store.severityCounts.high, MEDIUM: store.severityCounts.medium, LOW: store.severityCounts.low }"
          :key="level"
          :color="{ color: isDark ? SEVERITY_COLORS[level as keyof typeof SEVERITY_COLORS].bgDark : SEVERITY_COLORS[level as keyof typeof SEVERITY_COLORS].bg, textColor: isDark ? SEVERITY_COLORS[level as keyof typeof SEVERITY_COLORS].textDark : SEVERITY_COLORS[level as keyof typeof SEVERITY_COLORS].text, borderColor: isDark ? SEVERITY_COLORS[level as keyof typeof SEVERITY_COLORS].bgDark : SEVERITY_COLORS[level as keyof typeof SEVERITY_COLORS].bg }"
          size="small"
        >{{ level }}: {{ count }}</n-tag>
        <n-tag size="small">显示: {{ store.filteredFindings.length }} / {{ store.totalCount }}</n-tag>
      </n-space>
    </n-card>

    <n-card size="small">
      <n-data-table :single-line="false"
        :columns="columns"
        :data="store.filteredFindings"
        :row-key="(row: any) => row.id"
        :loading="store.loading"
        size="small"
        :max-height="500"
        virtual-scroll
        :row-props="rowProps"
        :pagination="{ pageSize: 50 }"
        @update:checked-row-keys="(keys: any[]) => store.selectedRowKeys = keys as any"
      />
    </n-card>

    <n-modal v-model:show="showDetail" preset="card" :title="'泄露详情 #' + selectedFinding?.id" style="max-width: 1100px">
      <n-descriptions
        v-if="selectedFinding"
        bordered
        :column="2"
        label-placement="left"
        size="small"
        :label-style="{ width: '120px', minWidth: '120px' }"
      >
        <n-descriptions-item label="Rule ID" :span="2">
          <n-text code>{{ selectedFinding.rule_id }}</n-text>
        </n-descriptions-item>
        <n-descriptions-item label="严重性">
          <SeverityBadge :severity="selectedFinding.severity" />
        </n-descriptions-item>
        <n-descriptions-item label="状态">
          <n-tag :type="statusTagType(selectedFinding)" size="small">{{ statusLabel(selectedFinding) }}</n-tag>
        </n-descriptions-item>
        <n-descriptions-item label="文件" :span="2">
          <n-text code>{{ selectedFinding.file_path }}:{{ selectedFinding.start_line }}-{{ selectedFinding.end_line }}</n-text>
        </n-descriptions-item>
        <n-descriptions-item label="Secret" :span="2">
          <n-input :value="selectedFinding.secret" type="textarea" :autosize="{ minRows: 2, maxRows: 6 }" readonly style="font-family: monospace; color: var(--n-error-color)" />
        </n-descriptions-item>
        <n-descriptions-item label="Entropy">{{ selectedFinding.entropy }}</n-descriptions-item>
        <n-descriptions-item label="项目">{{ selectedFinding.project_name }}</n-descriptions-item>
        <n-descriptions-item label="作者">{{ selectedFinding.author }}</n-descriptions-item>
        <n-descriptions-item label="AI 置信度">
          <n-tag
            v-if="selectedFinding.ai_confidence"
            size="small"
            :bordered="false"
            :color="{ textColor: '#fff', color: { high: '#18a058', medium: '#f0a020', low: '#d03050' }[selectedFinding.ai_confidence] || '#888' }"
          >{{ selectedFinding.ai_confidence.toUpperCase() }}</n-tag>
          <n-text v-else depth="3">-</n-text>
        </n-descriptions-item>
        <n-descriptions-item label="团队">
          <n-select
            v-model:value="selectedTeam"
            :options="store.teamOptions"
            placeholder="选择团队"
            clearable
            filterable
            style="width: 200px"
            @update:value="(v: string) => handleUpdateTeam(selectedFinding!.id, v)"
          />
        </n-descriptions-item>
        <n-descriptions-item label="分配人">
          <n-space align="center" :size="8">
            <n-select
              v-model:value="selectedAssigneeId"
              :options="memberOptions"
              placeholder="选择负责人"
              clearable
              filterable
              style="width: 200px"
              @update:value="(v: number) => handleAssignFromDetail(selectedFinding!.id, v)"
            />
            <n-button v-if="selectedFinding.assignee_id" size="tiny" type="error" ghost @click="handleUnassign(selectedFinding!)">取消分配</n-button>
          </n-space>
        </n-descriptions-item>
        <n-descriptions-item label="日期">{{ selectedFinding.commit_date }}</n-descriptions-item>
        <n-descriptions-item label="Commit" :span="2">
          <n-text code>{{ selectedFinding.commit_sha }}</n-text>
        </n-descriptions-item>
        <n-descriptions-item v-if="selectedFinding.git_url" label="Git URL" :span="2">
          <a :href="selectedFinding.git_url" target="_blank" rel="noopener noreferrer" :style="{ color: linkColor }">{{ selectedFinding.git_url }}</a>
        </n-descriptions-item>
        <n-descriptions-item v-if="selectedFinding.commit_msg" label="提交信息" :span="2">
          <n-text>{{ selectedFinding.commit_msg }}</n-text>
        </n-descriptions-item>
      </n-descriptions>
      <!-- Diff Viewer -->
      <div v-if="selectedFinding && selectedFinding.diff" style="margin-top: 12px">
        <DiffViewer :diff="selectedFinding.diff" title="代码片段" :start-line="selectedFinding.start_line || 1" :highlight-line="selectedFinding.start_line || 0" />
      </div>
      <template v-if="selectedFinding" #action>
        <n-space>
          <n-button size="small" type="warning" @click="handleMarkStatus(selectedFinding!.id, 'false_positive')">标记误报</n-button>
          <n-button size="small" type="success" @click="handleMarkStatus(selectedFinding!.id, 'confirmed')">标记已确认</n-button>
          <n-button
            size="small"
            type="info"
            ghost
            :loading="!!reanalyzingIds[selectedFinding.id]"
            @click="handleReanalyzeSingle(selectedFinding)"
          >
            <template #icon><n-icon><Sparkles /></n-icon></template>
            AI 重试
          </n-button>
          <n-button size="small" @click="showDetail = false">关闭</n-button>
        </n-space>
      </template>
    </n-modal>

    <!-- 分配弹窗（单人/批量复用） -->
    <n-modal v-model:show="showAssignDialog" preset="card" :title="assignDialogTitle" style="max-width: 600px">
      <n-space vertical>
        <div v-if="assignMode === 'single'">
          选中的 finding：
          <code>{{ assignTarget?.rule_id }} / {{ assignTarget?.file_path }}:{{ assignTarget?.start_line }}</code>
        </div>
        <div v-else>
          已选中 <strong>{{ store.selectedRowKeys.length }}</strong> 条 finding，分配给：
        </div>
        <n-select
          v-model:value="assignForm.assignee_id"
          :options="memberOptions"
          placeholder="选择负责人（按团队分组，可搜索）"
          filterable
          clearable
        />
        <n-input
          v-model:value="assignForm.note"
          type="textarea"
          :placeholder="`备注（可选，最多 500 字）`"
          :maxlength="500"
          show-count
        />
        <div v-if="assignMode === 'batch' && store.selectedRowKeys.length > 0">
          <n-text depth="3">冲突策略（已分配的 finding 如何处理）：</n-text>
          <n-radio-group v-model:value="assignForm.mode" style="margin-top: 8px">
            <n-space vertical>
              <n-radio value="overwrite">覆盖：重新分配（推荐）</n-radio>
              <n-radio value="skip">跳过：已分配的跳过</n-radio>
              <n-radio value="unassigned">仅未分配：只处理未分配的</n-radio>
            </n-space>
          </n-radio-group>
        </div>
      </n-space>
      <template #action>
        <n-space>
          <n-button @click="showAssignDialog = false">取消</n-button>
          <n-button type="primary" :loading="assigning" @click="submitAssign">确认分配</n-button>
        </n-space>
      </template>
    </n-modal>

    <n-modal v-model:show="showExportBatchModal" preset="dialog" title="选择导出批次" style="width: 480px">
      <n-select
        v-model:value="exportBatchId"
        :options="store.batchOptions"
        placeholder="请选择要导出的批次"
        filterable
        style="margin-top: 12px"
      />
      <template #action>
        <n-space>
          <n-button @click="showExportBatchModal = false">取消</n-button>
          <n-button type="primary" :loading="exporting" @click="doExportAssignments">确认导出</n-button>
        </n-space>
      </template>
    </n-modal>
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h, inject, type Ref } from 'vue'
import { useRoute } from 'vue-router'
import {
  NCard, NSpace, NSelect, NInput, NDataTable, NModal,
  NDescriptions, NDescriptionsItem, NTag, NButton, NText, NIcon,
  NRadio, NRadioGroup,
} from 'naive-ui'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
import { useFindingsStore, type Finding } from '../stores/findings'
import SeverityBadge from '../components/SeverityBadge.vue'
import { SEVERITY_COLORS } from '../components/severityColors'
import DiffViewer from '../components/DiffViewer.vue'
import { RefreshOutline, Sparkles } from '@vicons/ionicons5'

const darkMode = inject<Ref<boolean>>('darkMode', { value: false } as any)
const linkColor = computed(() => darkMode.value ? '#58A6FF' : '#4098fc')
const isDark = computed(() => darkMode.value)

function fmtDate(s: string) {
  if (!s) return '-'
  const d = new Date(s)
  return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')} ${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}:${String(d.getSeconds()).padStart(2,'0')}`
}

const store = useFindingsStore()
const route = useRoute()
const showDetail = ref(false)
const selectedFinding = ref<Finding | null>(null)
const selectedTeam = ref<string | null>(null)
// 详情弹窗里的分配人下拉绑定值（打开弹窗时同步当前 assignee_id）。
const selectedAssigneeId = ref<number | null>(null)

const severityOptions = [
  { label: 'HIGH', value: 'high' },
  { label: 'MEDIUM', value: 'medium' },
  { label: 'LOW', value: 'low' },
]

const statusOptions = [
  { label: '待处理', value: 'pending' },
  { label: '已确认', value: 'confirmed' },
  { label: '误报', value: 'false_positive' },
]

// 状态 tag type（A + C 方案：与 severity 区分色相）
// 误报走 info 蓝（sky 系）不与 severity 的 MEDIUM warning（amber 黄）撞
// 已确认走 success 绿，待处理走 default 灰
function statusTagType(f: Finding): 'error' | 'success' | 'info' | 'default' {
  if (f.is_false_positive) return 'info'
  if (f.reviewed) return 'success'
  return 'default'
}

function statusLabel(f: Finding): string {
  if (f.is_false_positive) return '误报'
  if (f.reviewed) return '已确认'
  return '待处理'
}

const columns = [
  { type: 'selection' as const },
  { title: 'Rule', key: 'rule_id', width: 160, ellipsis: { tooltip: true }, sorter: 'default' as const },
  { title: '严重性', key: 'severity', width: 90, render: (row: Finding) => h(SeverityBadge, { severity: row.severity }) },
  { title: '状态', key: 'status', width: 80, render: (row: Finding) => h(NTag, { type: statusTagType(row), size: 'small' }, () => statusLabel(row)) },
  { title: '文件', key: 'file_path', width: 300, ellipsis: { tooltip: true } },
  { title: '项目', key: 'project_name', width: 160, ellipsis: { tooltip: true }, sorter: 'default' as const },
  // 责任：团队 / 分配人 合并成一列，紧凑展示。
  { title: '责任', key: 'owner', width: 180, ellipsis: { tooltip: true }, render: (row: Finding) => h(NSpace, { size: 4, align: 'center', wrapItem: false }, () => {
    const items: any[] = []
    items.push(row.team_name
      ? h(NTag, { size: 'small', bordered: false, type: 'info' }, { default: () => row.team_name })
      : h(NText, { depth: 3, style: 'font-size: 12px' }, () => '无团队'))
    items.push(row.assignee_name
      ? h(NTag, { size: 'small', bordered: false, type: 'success' }, { default: () => row.assignee_name })
      : h(NText, { depth: 3, style: 'font-size: 12px' }, () => '未分配'))
    return items
  }) },
  { title: '日期', key: 'commit_date', width: 160, sorter: 'default' as const, render: (row: Finding) => fmtDate(row.commit_date) },
  // 操作精简为单个「详情」入口；分配/改派/AI重试/标记状态 都在详情弹窗里完成。
  { title: '操作', key: 'action', width: 90, fixed: 'right' as const, render: (row: Finding) => h(NButton, { size: 'tiny', type: 'primary', ghost: true, onClick: () => openDetail(row) }, { default: () => '详情' }) },
]

// 打开详情弹窗：行点击与「详情」按钮共用此入口。
function openDetail(row: Finding) {
  selectedFinding.value = row
  selectedTeam.value = row.team_name || null
  selectedAssigneeId.value = row.assignee_id || null
  showDetail.value = true
}

function rowProps(row: Finding) {
  return {
    style: row.is_false_positive ? 'opacity: 0.5' : 'cursor: pointer',
    onClick: (e: MouseEvent) => {
      // 点中复选框 / 按钮 / 链接等交互元素时不弹详情，避免误触。
      // 这些元素：Naive 的 selection 列复选框(.n-checkbox)、按钮(button/.n-button)、
      // 链接(a)、以及任何带 data-no-popup 标记的元素。
      const target = e.target as HTMLElement
      if (target.closest('.n-checkbox, button, a, [data-no-popup]')) return
      openDetail(row)
    },
  }
}

async function handleBatchFP() {
  const count = store.selectedRowKeys.length
  try {
    await store.batchMarkFalsePositive(store.selectedRowKeys)
    store.selectedRowKeys = []
    window.$message?.success(`已标记 ${count} 条为误报`)
  } catch (e: any) {
    window.$message?.error(e.message || '操作失败')
  }
}

async function handleMarkStatus(id: number, status: string) {
  try {
    await store.updateFindingStatus(id, status)
    showDetail.value = false
    window.$message?.success(status === 'false_positive' ? '已标记为误报' : '已标记为已确认')
  } catch (e: any) {
    window.$message?.error(e.message || '操作失败')
  }
}

async function handleUpdateTeam(id: number, teamName: string | null) {
  try {
    await store.updateFindingTeam(id, teamName || '')
    window.$message?.success(teamName ? `已修改团队为：${teamName}` : '已清除手动团队')
  } catch (e: any) {
    window.$message?.error(e.message || '操作失败')
  }
}

// 详情弹窗里直接分配/改派（复用 store.assignFinding，同步本地选中状态）。
async function handleAssignFromDetail(id: number, assigneeId: number | null) {
  if (!assigneeId) return
  try {
    await store.assignFinding(id, assigneeId, '', '')
    // 同步弹窗内的对象，避免关闭再打开才看到新分配人。
    if (selectedFinding.value?.id === id) {
      const m = store.teamMembers.find(x => x.id === assigneeId)
      selectedFinding.value.assignee_id = assigneeId
      selectedFinding.value.assignee_name = m?.nick_name || null
    }
    window.$message?.success('已分配')
  } catch (e: any) {
    window.$message?.error(e.message || '分配失败')
  }
}

// ============ Assignment UI ============
const showAssignDialog = ref(false)
const assignMode = ref<'single' | 'batch'>('single')
const assignTarget = ref<Finding | null>(null)
const assigning = ref(false)
const exporting = ref(false)
const autoAssigning = ref(false)
const reanalyzing = ref(false)
const reanalyzingIds = ref<Record<number, boolean>>({})
const showExportBatchModal = ref(false)
const exportBatchId = ref<number | null>(null)
const assignForm = ref<{ assignee_id: number | null; note: string; mode: string }>({
  assignee_id: null,
  note: '',
  mode: 'overwrite',
})

const assignDialogTitle = computed(() =>
  assignMode.value === 'single'
    ? (assignTarget.value?.assignee_id ? '改派泄露条目' : '分配泄露条目')
    : `批量分配 ${store.selectedRowKeys.length} 条`
)

const memberOptions = computed(() => {
  // 按部门分组，前端可选
  const groups: Record<string, Array<{ label: string; value: number }>> = {}
  for (const m of store.teamMembers) {
    if (!groups[m.dept_name]) groups[m.dept_name] = []
    groups[m.dept_name].push({ label: `${m.nick_name}（${m.user_name}）`, value: m.id })
  }
  return Object.entries(groups)
    .sort(([a], [b]) => a.localeCompare(b, 'zh-CN'))
    .map(([dept, members]) => ({ type: 'group', label: dept, key: dept, children: members }))
})

function openAssignDialog(row: Finding) {
  assignMode.value = 'single'
  assignTarget.value = row
  assignForm.value = {
    assignee_id: row.assignee_id || null,
    note: row.assignment_note || '',
    mode: 'overwrite',
  }
  showAssignDialog.value = true
}

function openBatchAssignDialog() {
  if (!store.selectedRowKeys.length) return
  assignMode.value = 'batch'
  assignTarget.value = null
  assignForm.value = { assignee_id: null, note: '', mode: 'overwrite' }
  showAssignDialog.value = true
}

async function submitAssign() {
  if (!assignForm.value.assignee_id) {
    window.$message?.warning('请选择负责人')
    return
  }
  assigning.value = true
  try {
    const assignedBy = ''  // 后端默认空，不接 LDAP 之前留空
    if (assignMode.value === 'single' && assignTarget.value) {
      await store.assignFinding(assignTarget.value.id, assignForm.value.assignee_id, assignForm.value.note, assignedBy)
      window.$message?.success('已分配')
    } else if (assignMode.value === 'batch') {
      const count = await store.batchAssignFindings(
        store.selectedRowKeys,
        assignForm.value.assignee_id,
        assignForm.value.note,
        assignForm.value.mode,
        assignedBy,
      )
      window.$message?.success(`已处理 ${count} 条`)
      store.selectedRowKeys = []
    }
    showAssignDialog.value = false
  } catch (e: any) {
    window.$message?.error(e.message || '分配失败')
  } finally {
    assigning.value = false
  }
}
async function handleReanalyzeSingle(row: Finding) {
  reanalyzingIds.value[row.id] = true
  try {
    const res = await invoke<{ analyzed: number; fp_count: number; assigned_count: number }>('analyze_single_finding', { findingId: row.id })
    const verdict = res.fp_count > 0 ? '预测误报' : '预测真泄露'
    window.$message?.success(`#${row.id} AI 重试完成：${verdict}${res.assigned_count ? '，已推荐分配人' : ''}`)
    await store.loadFindings()
  } catch (e: any) {
    window.$message?.error(e.message || 'AI 重试失败')
  } finally {
    delete reanalyzingIds.value[row.id]
  }
}

async function handleReanalyze() {
  const batchId = store.filterBatchId
  if (!batchId) { window.$message?.warning('请先选择批次'); return }
  reanalyzing.value = true
  try {
    const res = await invoke<{ analyzed: number; fp_count: number; assigned_count: number }>('analyze_findings_batch', { batchId, unanalyzedOnly: true })
    if (res.analyzed === 0) {
      window.$message?.info('当前批次没有待补跑的 HIGH/MEDIUM 记录')
    } else {
      window.$message?.success(`AI 补跑完成：分析 ${res.analyzed} 条，预测误报 ${res.fp_count} 条，推荐分配 ${res.assigned_count} 条`)
    }
    await store.loadFindings()
  } catch (e: any) {
    window.$message?.error(e.message || 'AI 补跑失败')
  } finally {
    reanalyzing.value = false
  }
}

async function handleAutoAssign() {
  const batchId = store.filterBatchId
  if (!batchId) { window.$message?.warning('请先选择批次'); return }
  const assignedCount = store.findings.filter(f => f.assignee_id).length
  const doAssign = async (overwrite: boolean) => {
    autoAssigning.value = true
    try {
      const res = await store.batchAutoAssign(batchId, overwrite)
      window.$message?.success(`已自动分配 ${res.assigned} 条`)
      await store.loadFindings()
    } catch (e: any) {
      window.$message?.error(e.message || '自动分配失败')
    } finally {
      autoAssigning.value = false
    }
  }
  if (assignedCount > 0) {
    window.$dialog?.warning({
      title: '存在已分配条目',
      content: `当前批次有 ${assignedCount} 条已分配，是否覆盖？`,
      positiveText: '覆盖已分配',
      negativeText: '仅分配未分配',
      onPositiveClick: () => doAssign(true),
      onNegativeClick: () => doAssign(false),
    })
  } else {
    doAssign(false)
  }
}

async function handleUnassign(row: Finding) {
  try {
    await store.unassignFinding(row.id)
    // 同步弹窗内的对象与下拉绑定值。
    if (selectedFinding.value?.id === row.id) {
      selectedFinding.value.assignee_id = null
      selectedFinding.value.assignee_name = null
      selectedAssigneeId.value = null
    }
    window.$message?.success('已取消分配')
  } catch (e: any) {
    window.$message?.error(e.message || '取消失败')
  }
}

async function handleExportAssignments() {
  if (!store.batchOptions.length) {
    window.$message?.warning('没有可用的批次')
    return
  }
  exportBatchId.value = store.batchOptions.length === 1 ? store.batchOptions[0].value : null
  showExportBatchModal.value = true
}

async function doExportAssignments() {
  if (!exportBatchId.value) {
    window.$message?.warning('请选择批次')
    return
  }
  exporting.value = true
  showExportBatchModal.value = false
  try {
    const dir = await openDialog({ directory: true, multiple: false, title: '选择导出目录' })
    if (!dir) return
    const paths = await store.exportAssignmentsXlsx(dir as string, exportBatchId.value)
    window.$message?.success(`已导出 ${paths.length} 个 xlsx 到 ${dir}`)
  } catch (e: any) {
    window.$message?.error(e.message || '导出失败')
  } finally {
    exporting.value = false
  }
}

onMounted(() => {
  const batchId = route.query.batch ? Number(route.query.batch) : undefined
  store.loadFindings(batchId)
  store.loadTeamMembers()  // 加载可选人员列表
})
</script>
