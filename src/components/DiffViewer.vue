<template>
  <n-card v-if="diffLines.length > 0" size="small" :title="title || 'Diff 片段'">
    <div class="diff-viewer">
      <div
        v-for="(line, idx) in diffLines"
        :key="idx"
        :class="['diff-line', line.type]"
      >
        <span class="line-num">{{ line.num }}</span>
        <pre>{{ line.content }}</pre>
      </div>
    </div>
    <n-text v-if="truncated" depth="3" style="font-size: 12px">... 仅显示前 {{ maxLines }} 行</n-text>
  </n-card>
  <n-card v-else size="small" title="Diff 片段">
    <n-empty description="暂无 Diff 数据" size="small" />
  </n-card>
</template>

<script setup lang="ts">
import { computed, inject, type Ref } from 'vue'
import { NCard, NText, NEmpty } from 'naive-ui'

const darkMode = inject<Ref<boolean>>('darkMode', { value: false } as any)
const isDark = computed(() => darkMode.value)

interface DiffLine {
  num: number
  content: string
  type: 'add' | 'remove' | 'context'
}

const props = withDefaults(defineProps<{
  diff?: string
  title?: string
  maxLines?: number
  startLine?: number
  highlightLine?: number
}>(), {
  diff: '',
  title: '',
  maxLines: 50,
  startLine: 1,
  highlightLine: 0,
})

const diffLines = computed<DiffLine[]>(() => {
  if (!props.diff) return []
  const lines = props.diff.split('\n').slice(0, props.maxLines)
  let num = props.startLine
  return lines.map(line => {
    const trimmed = line.trimStart()
    let type: DiffLine['type'] = 'context'
    if (trimmed.startsWith('+') && !trimmed.startsWith('+++')) type = 'add'
    else if (trimmed.startsWith('-') && !trimmed.startsWith('---')) type = 'remove'
    const result: DiffLine = { num, content: line, type }
    if (!trimmed.startsWith('\\')) num++
    return result
  })
})

const truncated = computed(() => {
  if (!props.diff) return false
  return props.diff.split('\n').length > props.maxLines
})
</script>

<style scoped>
.diff-viewer {
  background: v-bind("isDark ? '#0D1117' : '#F5F5F5'");
  border-radius: 4px;
  overflow-x: auto;
  font-family: 'JetBrains Mono', 'Fira Code', 'Consolas', monospace;
  font-size: 13px;
  line-height: 1.5;
}
.diff-line {
  display: flex;
  padding: 0 12px;
  min-height: 21px;
}
.diff-line.add {
  background: rgba(46, 160, 67, 0.15);
  color: #4ec9b0;
}
.diff-line.remove {
  background: rgba(248, 81, 73, 0.15);
  color: #f14c4c;
}
.diff-line.context {
  color: v-bind("isDark ? '#B1BAC4' : '#555'");
}
.line-num {
  display: inline-block;
  width: 40px;
  text-align: right;
  color: v-bind("isDark ? '#6B7280' : '#858585'");
  user-select: none;
  margin-right: 12px;
  flex-shrink: 0;
}
.diff-line pre {
  margin: 0;
  white-space: pre;
  overflow-x: auto;
}
</style>
