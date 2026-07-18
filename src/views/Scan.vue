<template>
  <n-space vertical :size="16">
    <n-grid :cols="5" :x-gap="12" :y-gap="12">
      <n-gi v-for="card in statCards" :key="card.label">
        <ColorStatCard
          :color="card.colorKey"
          :icon="card.icon"
          :label="card.label"
          :value="card.value"
        />
      </n-gi>
    </n-grid>

    <n-grid :cols="2" :x-gap="16" :y-gap="12">
      <n-gi>
        <n-card size="small" segmented>
          <template #header>
            <n-space align="center" :size="6">
              <n-icon :size="18" color="#1976d2"><SettingsOutline /></n-icon>
              <span>扫描配置</span>
            </n-space>
          </template>
          <template #header-extra>
            <n-space>
              <n-button
                v-if="!scanner.isScanning"
                type="primary"
                size="small"
                @click="handleStartScan"
              >
                <template #icon><n-icon><PlayOutline /></n-icon></template>
                开始扫描 ({{ selectedCount > 0 ? selectedCount : scanner.filteredScanProjects.length }})
              </n-button>
              <n-button
                v-else
                type="warning"
                size="small"
                @click="handleCancelScan"
              >
                <template #icon><n-icon><StopOutline /></n-icon></template>
                停止扫描
              </n-button>
            </n-space>
          </template>

          <n-form label-placement="left" label-width="80" :show-feedback="false">
            <n-form-item label="扫描模式">
              <n-radio-group v-model:value="scanner.scanMode" size="small">
                <n-radio-button value="no-git">
                  <n-space :size="4" align="center"><n-icon :size="14"><FlashOutline /></n-icon>快速扫描</n-space>
                </n-radio-button>
                <n-radio-button value="full">
                  <n-space :size="4" align="center"><n-icon :size="14"><GitBranchOutline /></n-icon>全量扫描</n-space>
                </n-radio-button>
              </n-radio-group>
            </n-form-item>
            <n-form-item label="并发数">
              <n-input-number v-model:value="scanner.concurrency" :min="1" :max="16" size="small" style="width: 120px" />
            </n-form-item>
            <n-form-item label="批次名称">
              <n-input v-model:value="scanner.batchName" placeholder="留空自动生成" size="small" clearable />
            </n-form-item>
          </n-form>
        </n-card>
      </n-gi>

      <n-gi>
        <n-card size="small" segmented>
          <template #header>
            <n-space align="center" :size="6">
              <n-icon :size="18" color="#1976d2"><FilterOutline /></n-icon>
              <span>项目筛选</span>
            </n-space>
          </template>
          <n-form label-placement="left" label-width="80" :show-feedback="false">
            <n-form-item label="关键词">
              <n-input
                v-model:value="scanner.projectFilter"
                :placeholder="`匹配 ${scanner.filteredScanProjects.length}/${scanner.enabledProjects.length} 个项目`"
                size="small"
                clearable
              />
            </n-form-item>
            <n-form-item label="指定项目">
              <n-select
                v-model:value="selectedProjectIds"
                :options="scanner.projectOptions"
                placeholder="留空扫描全部，或选择指定项目"
                size="small"
                clearable
                filterable
                multiple
                :max-tag-count="3"
                style="width: 100%"
              />
            </n-form-item>
            <n-form-item>
              <n-button
                size="small"
                type="primary"
                ghost
                :disabled="selectedCount === 0 || scanner.isScanning"
                @click="handleSelectedScan"
              >
                <template #icon><n-icon><SearchOutline /></n-icon></template>
                扫描选中项目 ({{ selectedCount }})
              </n-button>
            </n-form-item>
          </n-form>
        </n-card>
      </n-gi>
    </n-grid>

    <n-collapse v-if="scanner.enabledProjects.length > 0 && !scanner.isScanning">
      <n-collapse-item name="preview">
        <template #header>
          <n-space align="center" :size="6">
            <n-icon :size="16" color="#78909c"><ListOutline /></n-icon>
            <span>即将扫描的项目列表</span>
            <n-tag size="small" :bordered="false">{{ scanner.filteredScanProjects.length }} 个</n-tag>
          </n-space>
        </template>
        <n-data-table :single-line="false"
          :columns="previewColumns"
          :data="scanner.filteredScanProjects"
          :row-key="(row: any) => row.id"
          size="small"
          :max-height="200"
          virtual-scroll
          :pagination="{ pageSize: 10 }"
          :row-props="previewRowProps"
          :row-class-name="previewRowClass"
        />
      </n-collapse-item>
    </n-collapse>

    <template v-if="scanner.tasks.length > 0">
      <n-card size="small" class="scan-progress-card" segmented>
        <template #header>
          <n-space align="center" :size="6">
            <n-icon :size="18" color="#f57c00"><SpeedometerOutline /></n-icon>
            <span>实时进度</span>
          </n-space>
        </template>
        <template #header-extra>
          <n-tag
            v-if="scanner.isScanning"
            type="info"
            size="small"
            round
          >
            <template #icon><n-icon><SyncOutline class="spin" /></n-icon></template>
            {{ scanner.progressPct }}%
          </n-tag>
          <n-tag v-else-if="scanner.failedTasks > 0" type="warning" size="small" round>有失败</n-tag>
          <n-tag v-else type="success" size="small" round>已完成</n-tag>
        </template>

        <n-grid :cols="5" :x-gap="8" :y-gap="8" style="margin-bottom: 12px">
          <n-gi v-for="item in progressStats" :key="item.label">
            <div class="scan-progress-stat">
              <n-tag :type="item.type" :bordered="false" size="small" round>
                {{ item.label }} {{ item.value }}
              </n-tag>
            </div>
          </n-gi>
        </n-grid>

        <n-progress
          type="line"
          :percentage="scanner.progressPct"
          :status="scanner.isScanning ? 'default' : scanner.failedTasks > 0 ? 'error' : 'success'"
          :height="8"
          :border-radius="4"
          :show-indicator="false"
        />

        <n-text v-if="scanner.currentBatchId" depth="3" style="margin-top: 6px; display: block; font-size: 12px">
          批次 #{{ scanner.currentBatchId }}
          <span v-if="scanner.isScanning"> — 扫描中...</span>
          <span v-else-if="scanner.failedTasks > 0"> — 有 {{ scanner.failedTasks }} 个任务失败</span>
          <span v-else> — 全部完成</span>
        </n-text>
      </n-card>

      <n-card size="small" segmented>
        <template #header>
          <n-space align="center" :size="6">
            <n-icon :size="18" color="#388e3c"><TerminalOutline /></n-icon>
            <span>实时日志</span>
          </n-space>
        </template>
        <template #header-extra>
          <n-button size="small" quaternary @click="scanner.logs = []">
            <template #icon><n-icon><TrashOutline /></n-icon></template>
          </n-button>
        </template>
        <n-log
          :log="scanner.logs.join('\n')"
          :rows="12"
          class="scan-log"
          language="text"
        />
      </n-card>

      <n-card size="small" segmented>
        <template #header>
          <n-space align="center" :size="6">
            <n-icon :size="18" color="#5c6bc0"><LayersOutline /></n-icon>
            <span>扫描任务</span>
            <n-tag size="small" :bordered="false" round>{{ scanner.tasks.length }}</n-tag>
          </n-space>
        </template>
        <n-data-table :single-line="false"
          :columns="taskColumns"
          :data="scanner.tasks"
          :row-key="(row: any) => row.id"
          size="small"
          :max-height="400"
          virtual-scroll
        />
      </n-card>
    </template>

    <n-card size="small" segmented>
      <template #header>
        <n-space align="center" :size="6">
          <n-icon :size="18" color="#5c6bc0"><TimeOutline /></n-icon>
          <span>历史批次</span>
        </n-space>
      </template>
      <template #header-extra>
        <n-button size="small" quaternary @click="scanner.loadBatches()">
          <template #icon><n-icon><RefreshOutline /></n-icon></template>
        </n-button>
      </template>
      <n-data-table :single-line="false"
        :columns="batchColumns"
        :data="scanner.batches"
        :row-key="(row: any) => row.id"
        size="small"
        :max-height="300"
        virtual-scroll
        :pagination="{ pageSize: 10 }"
      />
    </n-card>
  </n-space>
</template>

<script setup lang="ts">
// 显式声明组件名，确保 App.vue 中 keep-alive 的 :include="['Scan']" 能稳定匹配。
defineOptions({ name: 'Scan' })
import { ref, computed, onMounted, onActivated, h } from 'vue'
import { useRouter } from 'vue-router'
import {
  NCard, NSpace, NGrid, NGi, NForm, NFormItem,
  NRadioGroup, NRadioButton, NInputNumber, NInput, NSelect,
  NCollapse, NCollapseItem, NProgress, NLog, NDataTable,
  NTag, NButton, NText, NIcon,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import {
  SettingsOutline, PlayOutline, StopOutline, FlashOutline, GitBranchOutline,
  FilterOutline, SearchOutline, ListOutline, SpeedometerOutline, SyncOutline,
  TerminalOutline, TrashOutline, LayersOutline, TimeOutline, RefreshOutline,
  FolderOutline, CheckmarkCircleOutline, FlameOutline,
} from '@vicons/ionicons5'
import ColorStatCard from '../components/ColorStatCard.vue'
import { useScannerStore } from '../stores/scanner'
import { useFindingsStore } from '../stores/findings'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

const router = useRouter()
const scanner = useScannerStore()
const findingsStore = useFindingsStore()

function fmtDate(s: string) {
  if (!s) return '-'
  const d = new Date(s)
  return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')} ${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}:${String(d.getSeconds()).padStart(2,'0')}`
}
const selectedProjectIds = ref<number[]>([])

const selectedCount = computed(() => selectedProjectIds.value.length)

const statusType = (s: string): 'default' | 'info' | 'success' | 'warning' | 'error' => {
  const map: Record<string, 'default' | 'info' | 'success' | 'warning' | 'error'> = {
    pending: 'default', running: 'info', done: 'success', failed: 'error', cancelled: 'warning',
  }
  return map[s] || 'default'
}

const statusLabel = (s: string) => {
  const map: Record<string, string> = { pending: '等待', running: '运行', done: '完成', failed: '失败', cancelled: '取消' }
  return map[s] || s
}

const statCards = computed(() => [
  { label: '可用项目', value: scanner.enabledProjects.length, colorKey: 'azure' as const,    icon: FolderOutline },
  { label: '已选中',   value: selectedCount.value, colorKey: 'green' as const,     icon: CheckmarkCircleOutline },
  { label: '扫描模式', value: scanner.scanMode === 'full' ? '全量' : '快速', colorKey: 'amber' as const, icon: SearchOutline },
  { label: '并发数',   value: scanner.concurrency, colorKey: 'baltic' as const,    icon: FlashOutline },
  { label: '发现泄露', value: scanner.totalFindings, colorKey: (scanner.totalFindings > 0 ? 'tangerine' : 'peach') as 'tangerine' | 'peach', icon: FlameOutline },
])

const progressStats = computed(() => [
  { label: '总计', value: scanner.tasks.length, type: 'default' as const },
  { label: '等待', value: scanner.pendingTasks, type: 'default' as const },
  { label: '运行', value: scanner.runningTasks, type: 'info' as const },
  { label: '完成', value: scanner.doneTasks - scanner.failedTasks, type: 'success' as const },
  { label: '发现', value: scanner.totalFindings, type: 'error' as const },
])

const previewColumns: DataTableColumns<any> = [
  { title: '服务名', key: 'sv_name', width: 200, ellipsis: true },
  { title: '系统名', key: 'sys_name', width: 150, ellipsis: true },
  { title: 'Git URL', key: 'git_url', ellipsis: { tooltip: true } },
]

// 点行 → 同步到上面“指定项目”n-select（2026-06-30，累加多选）
const previewRowProps = (row: any) => ({
  style: 'cursor: pointer;',
  onClick: () => {
    const idx = selectedProjectIds.value.indexOf(row.id)
    if (idx >= 0) {
      // 已选中 → 取消
      selectedProjectIds.value = selectedProjectIds.value.filter(id => id !== row.id)
    } else {
      // 未选中 → 累加
      selectedProjectIds.value = [...selectedProjectIds.value, row.id]
    }
  },
})
// 选中行高亮（与 selectedProjectIds 联动）
const previewRowClass = (row: any) =>
  selectedProjectIds.value.includes(row.id) ? 'preview-row-selected' : ''

const taskColumns: DataTableColumns<any> = [
  { title: 'ID', key: 'id', width: 60, align: 'right' as const },
  { title: '项目', key: 'project', width: 200, ellipsis: true },
  {
    title: '状态', key: 'status', width: 80,
    render: (row: any) => h(NTag, { type: statusType(row.status), size: 'small', round: true, bordered: false }, () => statusLabel(row.status)),
  },
  {
    title: '发现数', key: 'finding_count', width: 80, align: 'right' as const,
    render: (row: any) => row.finding_count > 0
      ? h(NTag, { type: 'error', size: 'small', round: true, bordered: false }, () => String(row.finding_count))
      : h('span', { style: 'color: var(--n-text-color-disabled, #999)' }, String(row.finding_count)),
  },
  { title: '消息', key: 'message', ellipsis: true },
]

const batchColumns: DataTableColumns<any> = [
  { title: 'ID', key: 'id', width: 60, align: 'right' as const },
  { title: '批次名称', key: 'batch_name', width: 250, ellipsis: true },
  { title: '模式', key: 'scan_mode', width: 80 },
  {
    title: '状态', key: 'status', width: 80,
    render: (row: any) => h(NTag, { type: statusType(row.status), size: 'small', round: true, bordered: false }, () => statusLabel(row.status)),
  },
  { title: '创建时间', key: 'created_at', width: 180, render: (row: any) => fmtDate(row.created_at) },
  {
    title: '操作', key: 'actions', width: 140,
    render: (row: any) => h(NSpace, { size: 4 }, () => {
      const items: any[] = [
        h(NButton, { size: 'small', type: 'primary', secondary: true, onClick: () => goToFindings(row.id) }, () => '查看'),
      ]
      if (row.status !== 'done') {
        items.push(h(NButton, { size: 'small', type: 'warning', secondary: true, onClick: () => handleRetryBatch(row.id) }, () => '重试'))
      }
      return items
    }),
  },
]

async function handleStartScan() {
  const projects = selectedCount.value > 0
    ? scanner.enabledProjects.filter(p => selectedProjectIds.value.includes(p.id))
    : scanner.filteredScanProjects
  const count = projects.length
  if (count === 0) {
    window.$message?.warning('没有可扫描的项目')
    return
  }
  const modeLabel = scanner.scanMode === 'full' ? '全量扫描' : '快速扫描'
  if (!window.confirm(`确认启动${modeLabel}？\n\n将扫描 ${count} 个项目，并发数: ${scanner.concurrency}`)) return
  try {
    if (selectedCount.value > 0) {
      await scanner.startScanForProjects(selectedProjectIds.value)
    } else {
      await scanner.startScan()
    }
  } catch (e: any) {
    window.$message?.error(e.message || '启动扫描失败')
  }
}

async function handleSelectedScan() {
  if (selectedProjectIds.value.length === 0) return
  try {
    await scanner.startScanForProjects(selectedProjectIds.value)
    selectedProjectIds.value = []
  } catch (e: any) {
    window.$message?.error(e.message || '启动扫描失败')
  }
}

function handleCancelScan() {
  scanner.cancelScan()
}

function goToFindings(batchId: number) {
  router.push({ name: 'Findings', query: { batch: String(batchId) } })
}

async function handleRetryBatch(batchId: number) {
  const batch = scanner.batches.find(b => b.id === batchId)
  if (!batch) return
  if (batch.status === 'done') {
    window.$message?.info('已完成批次无需重试')
    return
  }
  if (!window.confirm(`确认重试批次 #${batchId}？\n将重新扫描该批次中失败/待处理的任务`)) return
  try {
    await invoke<{ batch_id: number; task_count: number }>('retry_scan_batch', { batchId, concurrency: scanner.concurrency })
    window.$message?.success('重试批次已创建')
    scanner.loadBatches()
    scanner.isScanning = true
  } catch (e: any) {
    window.$message?.error(e.message || e || '重试失败')
  }
}

// 监听 AI 分析完成事件，扫描结束后自动刷新 findings 列表
listen('ai-analysis-done', async () => {
  await findingsStore.loadFindings()
})

onMounted(() => {
  scanner.initEventListeners()
  scanner.loadBatches()
  scanner.loadProjects()
})

// Scan 被 keep-alive 缓存，再次进入时 onMounted 不会触发；
// 用 onActivated 刷新项目/批次，保证切回本页能看到最新数据
// （例如在「项目管理」新添加的项目）。
onActivated(() => {
  scanner.loadProjects()
  scanner.loadBatches()
})
</script>

<style scoped>
.scan-stat-card {
  cursor: default;
}

.scan-stat-content {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.scan-stat-value {
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
}

.scan-stat-label {
  font-size: 12px;
  opacity: 0.6;
}

.scan-progress-stat {
  text-align: center;
}

.scan-log {
  background: var(--n-color-modal, #1e1e1e);
  border-radius: 6px;
  font-family: 'SF Mono', 'Fira Code', 'JetBrains Mono', monospace;
  font-size: 12px;
}

.spin {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}
</style>
