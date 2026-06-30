<template>
  <v-chart
    :option="chartOption"
    :style="{ height: height + 'px', width: '100%' }"
    autoresize
  />
</template>

<script setup lang="ts">
import { computed, inject, type Ref } from 'vue'
import { use } from 'echarts/core'
import { CanvasRenderer } from 'echarts/renderers'
import { PieChart, BarChart, LineChart } from 'echarts/charts'
import { TitleComponent, TooltipComponent, LegendComponent, GridComponent, VisualMapComponent } from 'echarts/components'
import VChart from 'vue-echarts'

use([CanvasRenderer, PieChart, BarChart, LineChart, TitleComponent, TooltipComponent, LegendComponent, GridComponent, VisualMapComponent])

type ChartType = 'pie' | 'bar' | 'line' | 'heatmap'

interface ChartDataItem {
  name: string
  value: number
  itemStyle?: Record<string, any>
}

interface SeriesItem {
  name: string
  data: number[]
  color?: string
}

const props = withDefaults(defineProps<{
  type: ChartType
  title?: string
  data?: ChartDataItem[]
  categories?: string[]
  xData?: string[]
  series?: SeriesItem[]
  height?: number
}>(), {
  type: 'bar',
  title: '',
  data: () => [],
  categories: () => [],
  xData: () => [],
  series: () => [],
  height: 280,
})

const darkMode = inject<Ref<boolean>>('darkMode', { value: false } as any)
const isDark = computed(() => darkMode.value)

const textColor = computed(() => isDark.value ? '#F0F6FC' : '#333')
const borderColor = computed(() => isDark.value ? 'rgba(48,54,61,0.8)' : '#fff')
const chartPrimary = computed(() => isDark.value ? '#58A6FF' : '#5c6bc0')
const chartGradient = computed(() => isDark.value
  ? [{ offset: 0, color: '#58A6FF' }, { offset: 1, color: '#BC8CFF' }]
  : [{ offset: 0, color: '#5c6bc0' }, { offset: 1, color: '#7c3aed' }]
)

// 跟 severityColors.ts 保持一致（A + C 方案，2026-06-30）
// 亮色：red-600 / amber-500 / lime-600 / sky-600
// 暗色：red-400 / amber-400 / lime-400 / sky-400
const severityColors: Record<string, string> = {
  CRITICAL: '#B91C1C',
  HIGH: '#DC2626',
  MEDIUM: '#F59E0B',
  LOW: '#65A30D',
  INFO: '#0284C7',
}

const darkSeverityColors: Record<string, string> = {
  CRITICAL: '#EF4444',
  HIGH: '#F87171',
  MEDIUM: '#FBBF24',
  LOW: '#A3E635',
  INFO: '#38BDF8',
}

function getSeverityColor(name: string) {
  return isDark.value ? (darkSeverityColors[name] || severityColors[name] || '#A855F7') : (severityColors[name] || '#5c6bc0')
}

const chartOption = computed(() => {
  const base: Record<string, any> = {
    tooltip: { trigger: props.type === 'pie' ? 'item' : 'axis' },
    textStyle: { color: textColor.value },
  }

  if (props.title) {
    base.title = { text: props.title, left: 'center', textStyle: { fontSize: 14, color: textColor.value } }
  }

  switch (props.type) {
    case 'pie':
      return {
        ...base,
        legend: { bottom: 0, textStyle: { color: textColor.value } },
        series: [{
          type: 'pie',
          radius: ['35%', '65%'],
          avoidLabelOverlap: false,
          itemStyle: { borderRadius: 6, borderColor: borderColor.value, borderWidth: 2 },
          label: { show: false, color: textColor.value },
          emphasis: { label: { show: true, fontSize: 14, fontWeight: 'bold' } },
          data: props.data.map(d => ({
            value: d.value,
            name: d.name,
            itemStyle: d.itemStyle || { color: getSeverityColor(d.name) },
          })),
        }],
      }

    case 'bar':
      return {
        ...base,
        grid: { left: 120, right: 40, top: 10, bottom: 10 },
        xAxis: { type: 'value', axisLabel: { color: textColor.value }, splitLine: { lineStyle: { color: borderColor.value } } },
        yAxis: {
          type: 'category',
          data: props.data.map(d => d.name).reverse(),
          axisLabel: { fontSize: 11, width: 100, overflow: 'truncate', color: textColor.value },
        },
        series: [{
          type: 'bar',
          data: props.data.map(d => d.value).reverse(),
          itemStyle: { color: chartPrimary.value, borderRadius: [0, 4, 4, 0] },
          barMaxWidth: 30,
        }],
      }

    case 'line': {
      const xAxis = { type: 'category', data: props.xData, axisLabel: { rotate: 30, fontSize: 11, color: textColor.value } }
      const yAxis = { type: 'value', axisLabel: { color: textColor.value }, splitLine: { lineStyle: { color: borderColor.value } } }
      if (props.series && props.series.length) {
        return {
          ...base,
          legend: { top: 0, textStyle: { color: textColor.value } },
          grid: { left: 50, right: 20, top: 40, bottom: 50 },
          xAxis,
          yAxis,
          series: props.series.map(s => ({
            type: 'line',
            name: s.name,
            data: s.data,
            smooth: true,
            lineStyle: { width: 2 },
            itemStyle: { color: s.color },
            areaStyle: { opacity: isDark.value ? 0.15 : 0.1 },
          })),
        }
      }
      return {
        ...base,
        grid: { left: 50, right: 20, top: 30, bottom: 30 },
        xAxis,
        yAxis,
        series: [{
          type: 'line',
          data: props.data.map(d => d.value),
          smooth: true,
          areaStyle: { opacity: isDark.value ? 0.2 : 0.15, color: chartGradient.value },
          lineStyle: { color: chartPrimary.value, width: 2 },
          itemStyle: { color: chartPrimary.value },
        }],
      }
    }

    case 'heatmap':
      return {
        ...base,
        grid: { left: 100, right: 40, top: 10, bottom: 40 },
        xAxis: { type: 'category', data: props.xData, axisLabel: { rotate: 30, fontSize: 11, color: textColor.value } },
        yAxis: { type: 'category', data: props.categories, axisLabel: { color: textColor.value } },
        visualMap: {
          min: 0,
          max: Math.max(...props.data.map(d => d.value), 1),
          calculable: true,
          orient: 'horizontal',
          left: 'center',
          bottom: 0,
          textStyle: { color: textColor.value },
          inRange: { color: isDark.value ? ['#0D1117', '#FF007A'] : ['#e8f5e9', '#ffcdd2'] },
        },
        series: [{
          type: 'heatmap',
          data: props.data.map((d, idx) => [idx, 0, d.value]),
          label: { show: true, fontSize: 10, color: textColor.value },
          emphasis: { itemStyle: { shadowBlur: 10, shadowColor: 'rgba(0, 0, 0, 0.5)' } },
        }],
      }

    default:
      return base
  }
})
</script>
