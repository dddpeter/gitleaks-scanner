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

    <!-- HTML 报告：全屏弹窗预览，纯白背景渲染，不受 Naive UI 卡片样式干扰 -->
    <n-modal
      v-model:show="previewVisible"
      preset="card"
      :title="`报告预览 - 批次 #${selectedBatch}`"
      style="width: 95vw; max-width: 1600px; top: 24px"
      :bordered="false"
      :segmented="false"
      size="huge"
      :mask-closable="true"
      :style-body="{ padding: 0, background: '#f0f2f5' }"
    >
      <template #header-extra>
        <n-space :size="8">
          <n-button size="small" type="primary" @click="handlePrintPdf">
            <template #icon><n-icon><PrintOutline /></n-icon></template>
            导出 PDF
          </n-button>
          <n-button size="small" @click="handleSave" :loading="saving">
            <template #icon><n-icon><DownloadOutline /></n-icon></template>
            保存 HTML
          </n-button>
        </n-space>
      </template>
      <div class="report-stage">
        <div v-if="reportFormat === 'html'" class="report-host" v-html="reportContent" />
        <n-input
          v-else
          :value="reportContent"
          type="textarea"
          :autosize="{ minRows: 10, maxRows: 40 }"
          readonly
        />
      </div>
    </n-modal>

    <!-- 报告已生成但未打开预览时的内嵌预览（仅小尺寸提示用，主入口是上面 modal） -->
    <n-card
      v-if="reportContent && !previewVisible && reportFormat === 'csv'"
      title="报告生成结果"
      size="small"
    >
      <n-input :value="reportContent" type="textarea" :autosize="{ minRows: 4, maxRows: 10 }" readonly />
    </n-card>

    <n-empty
      v-if="reportContent && !previewVisible && reportFormat === 'html'"
      description="HTML 报告已生成，点击上方『导出 PDF』或『保存 HTML』按钮，或重新点击『生成报告』重新预览"
      style="margin-top: 24px"
    >
      <template #extra>
        <n-button type="primary" @click="previewVisible = true">打开报告预览</n-button>
      </template>
    </n-empty>
  </n-space>
</template>

<style scoped>
.report-stage {
  /* 给报告一个独立画布，不被 Naive UI 主题污染 */
  background: #f0f2f5;
  padding: 0;
  max-height: calc(100vh - 220px);
  overflow: auto;
}
.report-host {
  /* 强制从应用主题里独立出来 */
  background: #f0f2f5;
}
</style>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import {
  NSpace, NCard, NSelect, NRadioGroup, NRadioButton,
  NButton, NInput, NIcon, NModal, NEmpty,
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
const previewVisible = ref(false)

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
      // HTML 报告：自动打开预览
      previewVisible.value = true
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
