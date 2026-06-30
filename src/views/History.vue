<template>
  <n-space vertical :size="16">
    <n-card title="历史对比" size="small">
      <n-space :size="16" style="margin-bottom: 16px">
        <n-select v-model:value="batchA" :options="batchOptions" filterable placeholder="批次 A" style="width: 300px" />
        <n-text depth="3" style="line-height: 34px">⇔</n-text>
        <n-select v-model:value="batchB" :options="batchOptions" filterable placeholder="批次 B" style="width: 300px" />
        <n-button type="primary" size="small" @click="loadComparison" :disabled="!batchA || !batchB">对比</n-button>
      </n-space>
    </n-card>

    <n-card v-if="hasCompared" title="对比结果" size="small">
      <n-space v-if="!comparison.length" style="padding: 16px 0">
        <n-text depth="3">该批次对比无有效泄露记录</n-text>
      </n-space>
      <template v-else>
        <n-space :size="16" style="margin-bottom: 16px">
          <n-statistic label="新增" :value="summary.newCount" />
          <n-statistic label="减少" :value="summary.resolvedCount" />
          <n-statistic label="不变" :value="summary.persistedCount" />
        </n-space>
        <n-data-table :single-line="false"
          :columns="detailColumns"
          :data="comparison"
          :row-key="(row: any) => row.project"
          size="small"
          :max-height="400"
          virtual-scroll
          :row-props="rowProps"
        />
      </template>
    </n-card>
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h } from 'vue'
import {
  NSpace, NCard, NSelect, NText, NButton,
  NStatistic, NDataTable, NTag,
} from 'naive-ui'
import { invoke } from '@tauri-apps/api/core'

interface BatchRow {
  id: number
  batch_name: string
  created_at: string | null
}

function fmtDate(s: string | null) {
  if (!s) return '-'
  const d = new Date(s)
  return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')} ${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}:${String(d.getSeconds()).padStart(2,'0')}`
}

interface ComparisonRow {
  project: string
  count_a: number
  count_b: number
  delta: number
}

const batches = ref<BatchRow[]>([])
const batchA = ref<number | null>(null)
const batchB = ref<number | null>(null)
const comparison = ref<ComparisonRow[]>([])
const hasCompared = ref(false)

const batchOptions = computed(() =>
  batches.value.map(b => ({ label: `#${b.id} ${b.batch_name} (${fmtDate(b.created_at)})`, value: b.id }))
)

const summary = computed(() => {
  let newCount = 0, resolvedCount = 0, persistedCount = 0
  for (const row of comparison.value) {
    if (row.delta > 0) newCount += row.delta
    else if (row.delta < 0) resolvedCount += Math.abs(row.delta)
    else persistedCount++
  }
  return { newCount, resolvedCount, persistedCount }
})

const detailColumns = [
  { title: '项目', key: 'project', width: 250 },
  { title: '批次 A', key: 'count_a', width: 100, align: 'right' as const },
  { title: '批次 B', key: 'count_b', width: 100, align: 'right' as const },
  { title: '变化', key: 'delta', width: 100, align: 'right' as const, render: (row: ComparisonRow) => {
    const type = row.delta > 0 ? 'error' : row.delta < 0 ? 'success' : 'default'
    const sign = row.delta > 0 ? '+' : ''
    return h(NTag, { type, size: 'small' }, () => `${sign}${row.delta}`)
  }},
]

async function loadBatches() {
  const data = await invoke<BatchRow[]>('get_scan_batches')
  batches.value = data
}

async function loadComparison() {
  if (!batchA.value || !batchB.value) return
  try {
    const data = await invoke<ComparisonRow[]>('get_history_comparison', { batchIdA: batchA.value, batchIdB: batchB.value })
    comparison.value = data
    hasCompared.value = true
  } catch (e: any) {
    comparison.value = []
    hasCompared.value = true
    window.$message?.error(e.message || '对比失败')
  }
}

function rowProps(row: ComparisonRow) {
  let bg = ''
  if (row.delta > 0) bg = 'rgba(211, 47, 47, 0.08)'       // 红色 — 新增泄露
  else if (row.delta < 0) bg = 'rgba(46, 160, 67, 0.08)'   // 绿色 — 已修复
  return bg ? { style: `background: ${bg}` } : {}
}

onMounted(() => loadBatches())
</script>
