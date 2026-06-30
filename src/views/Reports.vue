<template>
  <n-space vertical :size="16">
    <n-card title="报告导出" size="small">
      <template #header-extra>
        <n-space :size="8">
          <n-button type="primary" size="small" @click="handleGenerate" :loading="generating">
            <template #icon><n-icon><DocumentTextOutline /></n-icon></template>
            生成报告
          </n-button>
          <n-button v-if="reportContent" size="small" @click="handleSave" :loading="saving">
            <template #icon><n-icon><DownloadOutline /></n-icon></template>
            保存文件
          </n-button>
          <n-button v-if="reportContent && reportFormat === 'html'" size="small" @click="handlePrintPdf">
            <template #icon><n-icon><PrintOutline /></n-icon></template>
            导出 PDF
          </n-button>
        </n-space>
      </template>
      <n-space :size="16">
        <n-select v-model:value="selectedBatch" :options="batchOptions" filterable placeholder="选择批次" style="width: 280px" />
        <n-radio-group v-model:value="reportFormat">
          <n-radio-button value="html">HTML</n-radio-button>
          <n-radio-button value="csv">CSV</n-radio-button>
        </n-radio-group>
      </n-space>
    </n-card>

    <!-- 报告渲染区：直接在页面内渲染（已去掉 modal 弹窗，2026-06-30）
         强制 light color-scheme（CSS 在下方），不受 App 暗色模式影响 -->
    <n-card
      v-if="reportContent"
      :title="`报告预览 - 批次 #${selectedBatch}`"
      size="small"
    >
      <div class="report-stage">
        <div
          v-if="reportFormat === 'html'"
          class="report-host"
          v-html="reportContent"
        />
        <n-input
          v-else
          :value="reportContent"
          type="textarea"
          :autosize="{ minRows: 10, maxRows: 40 }"
          readonly
        />
      </div>
    </n-card>
  </n-space>
</template>

<style scoped>
.report-stage {
  /* 给报告一个独立画布，背景跟随 App 主题但内容强制 light */
  padding: 0;
  min-height: 400px;
  max-height: calc(100vh - 200px);
  overflow: auto;
  border-radius: 8px;
}
</style>

<style>
/* 报告区域强制 light color-scheme（2026-06-30）
   原因：报告 HTML 内部写死了亮色（body color:#333 / .stat-card background:white），
   App 切到暗色后，CSS 变量和继承会把这些覆盖成"白底白字"看不出。
   报告本身是独立交付物（导出 PDF / 另存 HTML），不应该跟 App 主题耦合。 */
.report-host {
  color-scheme: light !important;
  color: #333 !important;
  background: #f0f2f5 !important;
  /* 覆盖 Naive UI 变量继承，避免暗色模式污染报告内部元素 */
  --n-text-color: #333;
  --n-text-color-1: #1F2937;
  --n-text-color-2: #6B7280;
  --n-text-color-3: #9CA3AF;
  --n-text-color-disabled: #9CA3AF;
  --n-placeholder-color: #9CA3AF;
}
/* 非 scoped：覆盖 .report-host 内报告 HTML 自己的 .container max-width
   报告模板（gen_report_v2.py）默认 max-width: 1400px，
   在大屏幕下留白太多；这里放宽到 1600px，居中 */
.report-host .container {
  max-width: 1600px !important;
  margin: 0 auto !important;
  padding: 24px 32px !important;
}
</style>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import {
  NSpace, NCard, NSelect, NRadioGroup, NRadioButton,
  NButton, NInput, NIcon,
} from 'naive-ui'
import { invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'
import { writeFile } from '@tauri-apps/plugin-fs'
import { DocumentTextOutline, DownloadOutline, PrintOutline } from '@vicons/ionicons5'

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

const selectedBatch = ref<number | null>(null)
const reportFormat = ref<'html' | 'csv'>('html')
const reportContent = ref('')
const generating = ref(false)
const saving = ref(false)
const batches = ref<BatchRow[]>([])

const batchOptions = computed(() =>
  batches.value.map(b => ({
    label: `#${b.id} ${b.batch_name} (${fmtDate(b.created_at)})`,
    value: b.id,
  }))
)

async function loadBatches() {
  const data = await invoke<BatchRow[]>('get_scan_batches')
  batches.value = data
}

async function handleGenerate() {
  if (!selectedBatch.value) {
    window.$message?.warning('请先选择批次')
    return
  }
  generating.value = true
  try {
    const result = await invoke<string>('generate_report', {
      batchId: selectedBatch.value,
      format: reportFormat.value,
    })
    if (reportFormat.value === 'csv') {
      reportContent.value = `报告已生成到文件: ${result}`
      window.$message?.success(`CSV 报告已保存: ${result}`)
    } else {
      reportContent.value = result
      window.$message?.success('HTML 报告已生成')
    }
  } catch (e: any) {
    window.$message?.error(e.message || '生成报告失败')
  } finally {
    generating.value = false
  }
}

async function handleSave() {
  if (!reportContent.value) return
  const ext = reportFormat.value === 'html' ? 'html' : 'csv'
  const filters = [{ name: ext.toUpperCase(), extensions: [ext] }]

  const filePath = await save({
    defaultPath: `batch_${selectedBatch.value}_report.${ext}`,
    filters,
  })
  if (!filePath) return // user cancelled

  saving.value = true
  try {
    // For CSV, the backend already saved it; reportContent is just a message
    if (reportFormat.value === 'csv' && selectedBatch.value) {
      // Re-invoke to get the saved path, then copy
      const backendPath = await invoke<string>('generate_report', {
        batchId: selectedBatch.value,
        format: 'csv',
      })
      // Copy backend file to user-chosen location
      const { readFile } = await import('@tauri-apps/plugin-fs')
      const content = await readFile(backendPath)
      await writeFile(filePath, content)
    } else {
      await writeFile(filePath, new TextEncoder().encode(reportContent.value))
    }
    window.$message?.success(`已保存到: ${filePath}`)
  } catch (e: any) {
    window.$message?.error(e.message || '保存失败')
  } finally {
    saving.value = false
  }
}

function handlePrintPdf() {
  if (!reportContent.value) return
  // Open HTML in a new window for printing (Tauri's window.print() may have issues)
  const win = window.open('', '_blank')
  if (win) {
    win.document.write(reportContent.value)
    win.document.close()
    win.onload = () => {
      win.print()
    }
  } else {
    // Fallback: print current window
    window.print()
  }
}

onMounted(() => loadBatches())
</script>
