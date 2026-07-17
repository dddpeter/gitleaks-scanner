<template>
  <n-space vertical :size="16">
    <n-card title="项目管理" size="small">
      <template #header-extra>
        <n-space>
          <n-button type="primary" size="small" @click="openAddModal">
            <template #icon><n-icon><AddOutline /></n-icon></template>添加项目
          </n-button>
          <n-button type="primary" size="small" @click="importCsv">
            <template #icon><n-icon><FolderOpenOutline /></n-icon></template>导入 CSV
          </n-button>
          <n-button size="small" @click="importDb">
            <template #icon><n-icon><ServerOutline /></n-icon></template>从 repos.db 导入
          </n-button>
          <n-button size="small" @click="fetchProjects">
            <template #icon><n-icon><RefreshOutline /></n-icon></template>刷新
          </n-button>
          <n-button size="small" @click="handleBatchToggle">
            <template #icon><n-icon><component :is="allEnabled ? LockClosedOutline : LockOpenOutline" /></n-icon></template>
            {{ allEnabled ? '全部禁用' : '全部启用' }}
          </n-button>
        </n-space>
      </template>
      <n-input v-model:value="search" placeholder="搜索项目名/系统名" clearable style="margin-bottom: 12px" />
      <n-data-table :single-line="false"
        :columns="columns"
        :data="filteredProjects"
        :pagination="{ pageSize: 20 }"
        :row-key="row => row.id"
        size="small"
      />
      <n-text depth="3" style="margin-top: 8px; display: block">共 {{ projects.length }} 个项目</n-text>
    </n-card>

    <n-modal v-model:show="showAddModal" preset="card" title="添加项目" style="max-width: 500px">
      <n-form label-placement="left" label-width="80" :model="addForm">
        <n-form-item label="系统名" required>
          <n-input v-model:value="addForm.sys_name" placeholder="如: 支付系统" />
        </n-form-item>
        <n-form-item label="服务名" required>
          <n-input v-model:value="addForm.sv_name" placeholder="如: payment-service" />
        </n-form-item>
        <n-form-item label="Git URL" required>
          <n-input v-model:value="addForm.git_url" placeholder="https://gitlab.com/group/repo.git" />
        </n-form-item>
        <n-form-item label="团队">
          <n-select
            v-model:value="addForm.team_name"
            :options="teamOptions"
            placeholder="选择团队（可选）"
            clearable
            filterable
          />
        </n-form-item>
      </n-form>
      <template #action>
        <n-space>
          <n-button @click="showAddModal = false">取消</n-button>
          <n-button type="primary" :disabled="!addForm.sys_name || !addForm.sv_name || !addForm.git_url" @click="handleAdd">确认添加</n-button>
        </n-space>
      </template>
    </n-modal>

    <input ref="csvInput" type="file" accept=".csv" style="display: none" @change="handleCsvUpload" />
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { NCard, NButton, NSpace, NInput, NDataTable, NSwitch, NText, NIcon, NModal, NForm, NFormItem, NSelect, NTag, useMessage } from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { FolderOpenOutline, ServerOutline, LockClosedOutline, LockOpenOutline, AddOutline, RefreshOutline } from '@vicons/ionicons5'

interface Project { id: number; sys_name: string; sv_name: string; git_url: string; is_enabled: number; team_name: string | null }

const msg = useMessage()
const projects = ref<Project[]>([])
const search = ref('')
const csvInput = ref<HTMLInputElement>()
const allEnabled = ref(true)
const showAddModal = ref(false)
const addForm = ref({ sys_name: '', sv_name: '', git_url: '', team_name: null as string | null })
const teamOptions = ref<{ label: string; value: string }[]>([])

async function loadTeamOptions() {
  try {
    const teams = await invoke<{ dept_name: string; count: number }[]>('get_all_teams')
    teamOptions.value = teams.map(t => ({ label: `${t.dept_name} (${t.count})`, value: t.dept_name }))
  } catch { /* ignore */ }
}

function openAddModal() {
  addForm.value = { sys_name: '', sv_name: '', git_url: '', team_name: null }
  showAddModal.value = true
}

async function handleAdd() {
  try {
    await invoke('add_project', {
      sysName: addForm.value.sys_name,
      svName: addForm.value.sv_name,
      gitUrl: addForm.value.git_url,
      teamName: addForm.value.team_name,
    })
    msg.success('项目已添加')
    showAddModal.value = false
    await fetchProjects()
  } catch (err: any) {
    msg.error(`添加失败: ${err}`)
  }
}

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
    title: '团队', key: 'team_name', width: 180,
    render: (row: Project) => row.team_name
      ? h(NTag, { size: 'small', bordered: false, type: 'info', style: 'cursor: pointer' }, { default: () => row.team_name, suffix: () => h('span', { style: 'font-size:10px;opacity:0.5', onClick: (e: Event) => { e.stopPropagation(); handleTeamUpdate(row.id, '') } }, '✕') })
      : h(NSelect, {
          value: null,
          options: teamOptions.value,
          placeholder: '选择团队',
          clearable: true,
          filterable: true,
          size: 'small',
          style: 'width: 160px',
          onUpdateValue: (v: string) => handleTeamUpdate(row.id, v),
        }),
  },
  {
    title: '状态', key: 'is_enabled', width: 80,
    render: (row) => h(NSwitch, {
      value: !!row.is_enabled,
      onUpdateValue: () => toggleProject(row.id, row.is_enabled),
    }),
  },
]

async function handleTeamUpdate(id: number, teamName: string) {
  try {
    await invoke('update_project_team', { id, teamName: teamName || null })
    const p = projects.value.find(p => p.id === id)
    if (p) p.team_name = teamName || null
    msg.success(`团队已更新为：${teamName || '未分配'}`)
  } catch (err: any) {
    msg.error(`更新失败: ${err}`)
  }
}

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
  const selected = await open({
    multiple: false,
    filters: [{ name: 'SQLite DB', extensions: ['db', 'sqlite', 'sqlite3'] }],
  })
  if (!selected) return
  try {
    const result = await invoke<{ imported: number }>('import_projects_db', { dbPath: selected })
    msg.success(`导入 ${result.imported} 个项目`)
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

onMounted(() => {
  loadTeamOptions()
  fetchProjects()
})
</script>
