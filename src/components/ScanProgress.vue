<template>
  <n-card size="small">
    <n-space vertical>
      <n-space align="center">
        <n-text>扫描进度</n-text>
        <n-text depth="3">{{ done }} / {{ total }}</n-text>
      </n-space>
      <n-progress
        type="line"
        :percentage="percent"
        :status="errors > 0 ? 'error' : percent === 100 ? 'success' : 'default'"
        :color="activeColor"
        :height="12"
      />
      <n-space size="small">
        <n-text depth="3">成功: {{ done - errors }}</n-text>
        <n-text type="error">失败: {{ errors }}</n-text>
        <n-text depth="3">剩余: {{ total - done }}</n-text>
      </n-space>
    </n-space>
  </n-card>
</template>

<script setup lang="ts">
import { computed, inject } from 'vue'
import { NCard, NSpace, NText, NProgress } from 'naive-ui'
import { SCAN_PROGRESS_ACTIVE } from './severityColors'

const props = defineProps<{ done: number; total: number; errors: number }>()
const percent = computed(() => (props.total > 0 ? Math.round((props.done / props.total) * 100) : 0))

// 扫描进行中进度条走品牌蓝（仅 default 状态生效，error/success 走主题 status 色）
const darkMode = inject<{ value: boolean }>('darkMode', { value: false })
const activeColor = computed(() => darkMode.value ? SCAN_PROGRESS_ACTIVE.dark : SCAN_PROGRESS_ACTIVE.light)
</script>
