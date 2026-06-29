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
        <n-select v-model:value="selectedBatch" :options="batchOptions" placeholder="选择批次" style="width: 280px" />
        <n-radio-group v-model:value="reportFormat">
          <n-radio-button value="html">HTML</n-radio-button>
          <n-radio-button value="csv">CSV</n-radio-button>
        </n-radio-group>
      </n-space>
    </n-card>

    <n-card v-if="reportContent" title="报告预览" size="small">
      <div v-if="reportFormat === 'html'" v-html="reportContent" style="max-height: 600px; overflow: auto" />
      <n-input v-else :value="reportContent" type="textarea" :autosize="{ minRows: 10, maxRows: 40 }" readonly />
    </n-card>
  </n-space>
</template>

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

const selectedBatch = ref<number | null>(null)
const reportFormat = ref<'html' | 'csv'>('html')
const reportContent = ref('')
const generating = ref(false)
const saving = ref(false)
const batches = ref<BatchRow[]>([])

const batchOptions = computed(() =>
  batches.value.map(b => ({
    label: `#${b.id} ${b.batch_name} (${b.created_at ?? ''})`,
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
      await writeFile(filePath, reportContent.value)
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
