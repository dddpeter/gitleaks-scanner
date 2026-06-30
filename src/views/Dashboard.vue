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
        <n-card size="small">
          <template #header>泄露趋势</template>
          <template #header-extra>
            <n-radio-group v-model:value="trendRange" size="small">
              <n-radio-button value="7d">最近7天</n-radio-button>
              <n-radio-button value="30d">最近30天</n-radio-button>
              <n-radio-button value="1y">最近1年</n-radio-button>
            </n-radio-group>
          </template>
          <LeakChart
            type="line"
            :x-data="trendXData"
            :series="trendSeries"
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
      <n-data-table :single-line="false"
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
import { ref, computed, inject, watch, onMounted, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { NSpace, NGrid, NGi, NCard, NDataTable, NRadioGroup, NRadioButton } from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import LeakChart from '../components/LeakChart.vue'
import ColorStatCard from '../components/ColorStatCard.vue'
import { TREND_COLORS, SEVERITY_COLORS, type TrendSeries, type SeverityLevel } from '../components/severityColors'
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
  rule_distribution: Array<{ rule_id: string; count: number }>
  severity_distribution: Record<string, number>
  system_distribution: Array<{ sys_name: string; count: number }>
}

const stats = ref<DashboardStats>({
  total_projects: 0, valid_leaks: 0, high_count: 0,
  fp_count: 0, clean_projects: 0, total_batches: 0,
  rule_distribution: [],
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

// Trend — cumulative leaked / unresolved / resolved over time
const darkMode = inject<Ref<boolean>>('darkMode', { value: false } as any)
interface TrendPoint { date: string; leaked: number; resolved: number; unresolved: number; fp: number }
const trend = ref<TrendPoint[]>([])
const trendRange = ref<'7d' | '30d' | '1y'>('7d')
const trendXData = computed(() => trend.value.map(p => p.date.slice(5)))
// trend 4 条线：使用 TREND_COLORS 色板（避开 severity 5 段色相，2026-06-30）
const trendSeries = computed(() => {
  const dark = darkMode.value
  const t = (key: TrendSeries) => dark ? TREND_COLORS[key].dark : TREND_COLORS[key].light
  return [
    { name: '已泄露', data: trend.value.map(p => p.leaked), color: t('leaked') },
    { name: '未解决', data: trend.value.map(p => p.unresolved), color: t('unresolved') },
    { name: '已解决', data: trend.value.map(p => p.resolved), color: t('resolved') },
    { name: '误报',   data: trend.value.map(p => p.fp),         color: t('fp') },
  ]
})
async function loadTrend() {
  try {
    trend.value = await invoke<TrendPoint[]>('get_leak_trend', { range: trendRange.value })
  } catch (e: any) {
    console.error('Failed to load trend:', e)
  }
}
watch(trendRange, () => loadTrend())

// Severity pie chart
// severity 饼图：5 段色与 SeverityBadge / LeakChart 完全一致（2026-06-30）
const severityData = computed(() => {
  const dark = darkMode.value
  const c = (level: SeverityLevel) => dark ? SEVERITY_COLORS[level].chartDark : SEVERITY_COLORS[level].chart
  return [
    { name: 'CRITICAL', value: stats.value.severity_distribution.critical || stats.value.severity_distribution.high || 0, itemStyle: { color: c('CRITICAL') } },
    { name: 'HIGH',     value: stats.value.severity_distribution.high || 0,     itemStyle: { color: c('HIGH') } },
    { name: 'MEDIUM',   value: stats.value.severity_distribution.medium || 0,   itemStyle: { color: c('MEDIUM') } },
    { name: 'LOW',      value: stats.value.severity_distribution.low || 0,      itemStyle: { color: c('LOW') } },
    { name: 'INFO',     value: stats.value.severity_distribution.info || 0,     itemStyle: { color: c('INFO') } },
  ]
})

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

onMounted(() => { loadStats(); loadTrend() })
</script>
