<template>
  <n-space vertical :size="16">
    <!-- Stat Cards (炫彩玻璃) -->
    <n-grid :cols="6" :x-gap="12" :y-gap="12">
      <n-gi v-for="card in statCards" :key="card.label">
        <ColorStatCard
          :color="card.colorKey"
          :icon="card.icon"
          :label="card.label"
          :value="card.value"
        />
      </n-gi>
    </n-grid>

    <!-- Trend + Severity Row -->
    <n-grid :cols="2" :x-gap="12" :y-gap="12">
      <n-gi>
        <n-card title="泄露趋势（按批次）" size="small">
          <LeakChart
            type="line"
            :x-data="trendXData"
            :data="trendData"
            :height="280"
          />
        </n-card>
      </n-gi>
      <n-gi>
        <n-card title="严重性分布" size="small">
          <LeakChart
            type="pie"
            :data="severityData"
            :height="280"
          />
        </n-card>
      </n-gi>
    </n-grid>

    <!-- Top Rules + System Heatmap Row -->
    <n-grid :cols="2" :x-gap="12" :y-gap="12">
      <n-gi>
        <n-card title="Top 10 规则" size="small">
          <LeakChart
            type="bar"
            :categories="ruleCategories"
            :data="ruleData"
            :height="300"
          />
        </n-card>
      </n-gi>
      <n-gi>
        <n-card title="系统泄露排行" size="small">
          <LeakChart
            type="bar"
            :data="systemBarData"
            :height="300"
          />
        </n-card>
      </n-gi>
    </n-grid>

    <!-- System Ranking Table -->
    <n-card title="系统泄露排行" size="small">
      <n-data-table
        :columns="systemColumns"
        :data="systemRanking"
        :row-key="(row: any) => row.name"
        size="small"
        :max-height="300"
      />
    </n-card>
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { NSpace, NGrid, NGi, NCard, NDataTable } from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import LeakChart from '../components/LeakChart.vue'
import ColorStatCard from '../components/ColorStatCard.vue'
import {
  FlameOutline, WarningOutline, FolderOutline, GitCompareOutline,
  ShieldCheckmarkOutline, CheckmarkDoneOutline,
} from '@vicons/ionicons5'

interface DashboardStats {
  total_projects: number
  valid_leaks: number
  high_count: number
  fp_count: number
  clean_projects: number
  total_batches: number
  batches: Array<{ id: number; batch_name: string; created_at: string; leak_count: number; valid_count: number }>
  rule_distribution: Array<{ rule_id: string; count: number }>
  severity_distribution: Record<string, number>
  system_distribution: Array<{ sys_name: string; count: number }>
}

const stats = ref<DashboardStats>({
  total_projects: 0, valid_leaks: 0, high_count: 0,
  fp_count: 0, clean_projects: 0, total_batches: 0,
  batches: [], rule_distribution: [],
  severity_distribution: {}, system_distribution: [],
})

const statCards = computed(() => [
  { label: '有效泄露', value: stats.value.valid_leaks, colorKey: 'tangerine' as const, icon: FlameOutline },
  { label: '高危',     value: stats.value.high_count,  colorKey: 'red' as const,      icon: WarningOutline },
  { label: '项目数',   value: stats.value.total_projects, colorKey: 'azure' as const, icon: FolderOutline },
  { label: '扫描批次', value: stats.value.total_batches, colorKey: 'baltic' as const, icon: GitCompareOutline },
  { label: '误报',     value: stats.value.fp_count,     colorKey: 'peach' as const,   icon: ShieldCheckmarkOutline },
  { label: '干净项目', value: stats.value.clean_projects, colorKey: 'green' as const, icon: CheckmarkDoneOutline },
])

function fmtDate(s: string) {
  if (!s) return '-'
  const d = new Date(s)
  return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')} ${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}:${String(d.getSeconds()).padStart(2,'0')}`
}

// Trend line chart — leak count per batch over time
const trendXData = computed(() =>
  stats.value.batches.map(b => fmtDate(b.created_at).slice(5))
)
const trendData = computed(() =>
  stats.value.batches.map(b => ({ name: b.batch_name, value: b.valid_count }))
)

// Severity pie chart
const severityData = computed(() => [
  { name: 'HIGH', value: stats.value.severity_distribution.high || 0, itemStyle: { color: '#d32f2f' } },
  { name: 'MEDIUM', value: stats.value.severity_distribution.medium || 0, itemStyle: { color: '#f57c00' } },
  { name: 'LOW', value: stats.value.severity_distribution.low || 0, itemStyle: { color: '#fbc02d' } },
  { name: 'INFO', value: stats.value.severity_distribution.info || 0, itemStyle: { color: '#1976d2' } },
])

// Top 10 rules bar
const ruleCategories = computed(() =>
  stats.value.rule_distribution.slice(0, 10).map(r => r.rule_id)
)
const ruleData = computed(() =>
  stats.value.rule_distribution.slice(0, 10).map(r => ({ name: r.rule_id, value: r.count }))
)

// System bar chart — leaks per system
const systemBarData = computed(() =>
  [...stats.value.system_distribution]
    .sort((a, b) => b.count - a.count)
    .slice(0, 15)
    .map(s => ({ name: s.sys_name, value: s.count }))
)

// System ranking table
const systemColumns: DataTableColumns<any> = [
  { title: '系统', key: 'name', ellipsis: true },
  { title: '发现数', key: 'count', width: 100, align: 'right' as const },
  {
    title: '占比', key: 'percent', width: 100, align: 'right' as const,
    render: (row: any) => stats.value.valid_leaks > 0
      ? (row.count / stats.value.valid_leaks * 100).toFixed(1) + '%'
      : '0%',
  },
]
const systemRanking = computed(() =>
  [...stats.value.system_distribution]
    .map(s => ({ name: s.sys_name, count: s.count }))
    .sort((a, b) => b.count - a.count)
)

async function loadStats() {
  try {
    const data = await invoke<DashboardStats>('get_dashboard_stats')
    stats.value = data
  } catch (e: any) {
    console.error('Failed to load dashboard stats:', e)
  }
}

onMounted(() => loadStats())
</script>
