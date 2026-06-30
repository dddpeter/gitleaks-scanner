<template>
  <n-tag
    :color="{ color: color.bg, textColor: color.text, borderColor: color.bg }"
    size="small"
    round
    :style="isDark ? { backgroundColor: color.bgDark, color: color.textDark, borderColor: color.bgDark } : undefined"
  >
    {{ label }}
  </n-tag>
</template>

<script setup lang="ts">
import { computed, inject } from 'vue'
import { NTag } from 'naive-ui'
import { SEVERITY_COLORS, normalizeSeverity, type SeverityLevel } from './severityColors'

const props = defineProps<{ severity: string }>()

// 暗色模式从 App.vue provide 注入
const darkMode = inject<{ value: boolean }>('darkMode', { value: false })
const isDark = computed(() => darkMode.value)

const label = computed(() => normalizeSeverity(props.severity))

const color = computed(() => SEVERITY_COLORS[label.value as SeverityLevel])
</script>
