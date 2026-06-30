<template>
  <n-space vertical :size="16">
    <n-card title="泄露发现" size="small">
      <template #header-extra>
        <n-space>
          <n-button
            type="error"
            size="small"
            :disabled="!store.selectedRowKeys.length"
            @click="handleBatchFP"
          >
            批量标记误报 ({{ store.selectedRowKeys.length }})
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
          <n-button size="small" @click="showDetail = false">关闭</n-button>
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
} from 'naive-ui'
import { useFindingsStore, type Finding } from '../stores/findings'
import SeverityBadge from '../components/SeverityBadge.vue'
import { SEVERITY_COLORS } from '../components/severityColors'
import DiffViewer from '../components/DiffViewer.vue'
import { RefreshOutline, LinkOutline } from '@vicons/ionicons5'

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
  { title: '文件', key: 'file_path', width: 280, ellipsis: { tooltip: true } },
  { title: '行号', key: 'start_line', width: 70, align: 'right' as const },
  { title: '项目', key: 'project_name', width: 160, ellipsis: { tooltip: true }, sorter: 'default' as const },
  { title: 'Git URL', key: 'git_url', width: 120, ellipsis: { tooltip: true }, render: (row: Finding) => row.git_url ? h('a', { href: row.git_url, target: '_blank', rel: 'noopener noreferrer', style: `color: ${linkColor.value}; text-decoration: none` }, [h(NIcon, { size: 14, style: 'vertical-align: middle' }, () => h(LinkOutline)), ' 打开']) : h(NText, { depth: 3 }, () => '-') },
  { title: 'Secret', key: 'secret', width: 160, ellipsis: { tooltip: true }, render: (row: Finding) => maskSecret(row.secret) },
  { title: '作者', key: 'author', width: 120, ellipsis: { tooltip: true } },
  { title: '团队', key: 'team_name', width: 150, ellipsis: { tooltip: true }, render: (row: any) => h(NTag, { size: 'small', bordered: false, type: row.team_name ? 'info' : 'default' }, { default: () => row.team_name || '-' }) },
  { title: '日期', key: 'commit_date', width: 170, render: (row: Finding) => fmtDate(row.commit_date) },
  { title: 'Commit', key: 'commit_sha', width: 100, ellipsis: { tooltip: true }, render: (row: Finding) => h(NTag, { size: 'small', bordered: false }, () => row.commit_sha?.slice(0, 8) || '') },
]

function maskSecret(s: string) {
  if (!s || s.length <= 8) return s
  return s.slice(0, 4) + '****' + s.slice(-4)
}

function rowProps(row: Finding) {
  return {
    style: row.is_false_positive ? 'opacity: 0.5' : 'cursor: pointer',
    onClick: () => { selectedFinding.value = row; selectedTeam.value = row.team_name || null; showDetail.value = true },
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

onMounted(() => {
  const batchId = route.query.batch ? Number(route.query.batch) : undefined
  store.loadFindings(batchId)
})
</script>
