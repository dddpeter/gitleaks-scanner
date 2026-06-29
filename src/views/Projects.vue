<template>
  <n-space vertical :size="16">
    <n-card title="项目管理" size="small">
      <template #header-extra>
        <n-space>
          <n-button type="primary" size="small" @click="importCsv">
            <template #icon><n-icon><FolderOpenOutline /></n-icon></template>导入 CSV
          </n-button>
          <n-button size="small" @click="importDb">
            <template #icon><n-icon><ServerOutline /></n-icon></template>从 repos.db 导入
          </n-button>
          <n-button size="small" @click="handleBatchToggle">
            <template #icon><n-icon><component :is="allEnabled ? LockClosedOutline : LockOpenOutline" /></n-icon></template>
            {{ allEnabled ? '全部禁用' : '全部启用' }}
          </n-button>
        </n-space>
      </template>
      <n-input v-model:value="search" placeholder="搜索项目名/系统名" clearable style="margin-bottom: 12px" />
      <n-data-table
        :columns="columns"
        :data="filteredProjects"
        :pagination="{ pageSize: 20 }"
        :row-key="row => row.id"
        size="small"
      />
      <n-text depth="3" style="margin-top: 8px; display: block">共 {{ projects.length }} 个项目</n-text>
    </n-card>

    <input ref="csvInput" type="file" accept=".csv" style="display: none" @change="handleCsvUpload" />
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { NCard, NButton, NSpace, NInput, NDataTable, NSwitch, NText, NIcon, useMessage } from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { FolderOpenOutline, ServerOutline, LockClosedOutline, LockOpenOutline } from '@vicons/ionicons5'

interface Project { id: number; sys_name: string; sv_name: string; git_url: string; is_enabled: number }

const msg = useMessage()
const projects = ref<Project[]>([])
const search = ref('')
const csvInput = ref<HTMLInputElement>()
const allEnabled = ref(true)

const filteredProjects = computed(() => {
  if (!search.value) return projects.value
  const q = search.value.toLowerCase()
  return projects.value.filter(p => p.sys_name.toLowerCase().includes(q) || p.sv_name.toLowerCase().includes(q) || p.git_url.toLowerCase().includes(q))
})

const columns: DataTableColumns<Project> = [
  { title: 'ID', key: 'id', width: 60 },
  { title: '系统名', key: 'sys_name', width: 150 },
  { title: '服务名', key: 'sv_name', width: 180 },
  {
    title: 'Git 仓库', key: 'git_url', ellipsis: { tooltip: true },
    render: (row: Project) => h(NText, { code: true, style: 'font-size: 12px' }, () => row.git_url),
  },
  {
    title: '状态', key: 'is_enabled', width: 80,
    render: (row) => h(NSwitch, {
      value: !!row.is_enabled,
      onUpdateValue: () => toggleProject(row.id, row.is_enabled),
    }),
  },
]

async function fetchProjects() {
  projects.value = await invoke<Project[]>('get_projects')
  allEnabled.value = projects.value.every(p => p.is_enabled)
}

async function toggleProject(id: number, current: number) {
  await invoke('toggle_project', { id, enabled: current ? 0 : 1 })
  await fetchProjects()
}

async function importCsv() {
  csvInput.value?.click()
}

async function handleCsvUpload(e: Event) {
  const file = (e.target as HTMLInputElement).files?.[0]
  if (!file) return
  const text = await file.text()
  try {
    const result = await invoke<{ imported: number }>('import_projects_csv', { csvContent: text })
    msg.success(`导入 ${result.imported} 个项目`)
    await fetchProjects()
  } catch (err: any) {
    msg.error(`导入失败: ${err}`)
  }
}

async function importDb() {
  try {
    const result = await invoke<{ imported: number }>('import_projects_db', { dbPath: '/works/scan_workspace/repos.db' })
    msg.success(`从 repos.db 导入 ${result.imported} 个项目`)
    await fetchProjects()
  } catch (err: any) {
    msg.error(`导入失败: ${err}`)
  }
}

async function handleBatchToggle() {
  const enabled = allEnabled.value ? 0 : 1
  for (const p of projects.value) {
    await invoke('toggle_project', { id: p.id, enabled })
  }
  await fetchProjects()
}

onMounted(fetchProjects)
</script>
