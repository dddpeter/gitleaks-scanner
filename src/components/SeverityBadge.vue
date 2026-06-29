<template>
  <n-tag :type="tagType" size="small" round>{{ label }}</n-tag>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { NTag } from 'naive-ui'

const props = defineProps<{ severity: string }>()

const tagMap: Record<string, { type: 'error' | 'warning' | 'default' | 'info'; label: string }> = {
  high: { type: 'error', label: 'HIGH' },
  medium: { type: 'warning', label: 'MEDIUM' },
  low: { type: 'default', label: 'LOW' },
  info: { type: 'info', label: 'INFO' },
  HIGH: { type: 'error', label: 'HIGH' },
  MEDIUM: { type: 'warning', label: 'MEDIUM' },
  LOW: { type: 'default', label: 'LOW' },
  INFO: { type: 'info', label: 'INFO' },
}

const tagType = computed(() => tagMap[props.severity]?.type ?? 'default')
const label = computed(() => tagMap[props.severity]?.label ?? props.severity.toUpperCase())
</script>
