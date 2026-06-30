import { defineStore } from 'pinia'
import { ref, computed, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'

export interface ScanTask {
  id: number
  project: string
  git_url: string
  status: 'pending' | 'running' | 'done' | 'failed' | 'cancelled'
  finding_count: number
  message: string
}

export interface ScanBatch {
  id: number
  batch_name: string
  scan_mode: string
  status: string
  started_at: string | null
  finished_at: string | null
  created_at: string | null
}

export interface ProjectInfo {
  id: number
  sys_name: string
  sv_name: string
  git_url: string
  is_enabled: number
}

function nowStamp(): string {
  const d = new Date()
  const p = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())} ${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`
}

export const useScannerStore = defineStore('scanner', () => {
  const isScanning = ref(false)
  const batches = ref<ScanBatch[]>([])
  const tasks = ref<ScanTask[]>([])
  const currentBatchId = ref<number | null>(null)
  const scanMode = ref<'full' | 'no-git'>('no-git')
  const concurrency = ref(4)
  const projectFilter = ref('')
  const batchName = ref('')
  const logs = ref<string[]>([])
  const selectedProjectId = ref<number | null>(null)
  const projectOptions = ref<{ label: string; value: number }[]>([])
  const allProjects = ref<ProjectInfo[]>([])

  const pendingTasks = computed(() => tasks.value.filter(t => t.status === 'pending').length)
  const runningTasks = computed(() => tasks.value.filter(t => t.status === 'running').length)
  const doneTasks = computed(() => tasks.value.filter(t => t.status === 'done' || t.status === 'failed' || t.status === 'cancelled').length)
  const failedTasks = computed(() => tasks.value.filter(t => t.status === 'failed').length)
  const totalFindings = computed(() => tasks.value.reduce((sum, t) => sum + t.finding_count, 0))
  const progressPct = computed(() =>
    tasks.value.length > 0 ? Math.round(doneTasks.value / tasks.value.length * 100) : 0
  )

  const enabledProjects = computed(() => allProjects.value.filter(p => p.is_enabled))
  const filteredScanProjects = computed(() => {
    if (!projectFilter.value) return enabledProjects.value
    const kw = projectFilter.value.toLowerCase()
    return enabledProjects.value.filter(p =>
      p.sv_name.toLowerCase().includes(kw) ||
      p.sys_name.toLowerCase().includes(kw) ||
      p.git_url.toLowerCase().includes(kw)
    )
  })

  function addLog(msg: string) {
    const ts = new Date().toLocaleTimeString('zh-CN', { hour12: false })
    logs.value.push(`[${ts}] ${msg}`)
    if (logs.value.length > 500) logs.value.splice(0, logs.value.length - 500)
  }

  async function startScan() {
    isScanning.value = true
    tasks.value = []
    logs.value = []

    const name = batchName.value || `${scanMode.value === 'full' ? '全量' : '快速'}扫描 ${nowStamp()}`

    try {
      const result = await invoke<{ batch_id: number; task_count: number }>('start_scan', {
        mode: scanMode.value,
        projectKey: projectFilter.value || null,
        concurrency: concurrency.value,
        batchName: name,
      })
      currentBatchId.value = result.batch_id
      addLog(`批次 #${result.batch_id} 已创建，共 ${result.task_count} 个任务`)
    } catch (e: any) {
      isScanning.value = false
      addLog(`❌ 启动失败: ${e}`)
      throw new Error(e)
    }
  }

  async function startSingleProject(projectId: number) {
    const project = allProjects.value.find(p => p.id === projectId)
    if (!project) return

    isScanning.value = true
    tasks.value = []
    logs.value = []

    const name = batchName.value || `${project.sv_name} ${nowStamp()}`
    try {
      const result = await invoke<{ batch_id: number; task_count: number }>('start_scan', {
        mode: scanMode.value,
        projectKey: project.sv_name,
        concurrency: 1,
        batchName: name,
      })
      currentBatchId.value = result.batch_id
      addLog(`单项目扫描 #${result.batch_id}: ${project.sv_name}`)
    } catch (e: any) {
      isScanning.value = false
      addLog(`❌ 启动失败: ${e}`)
      throw new Error(e)
    }
  }

  async function startScanForProjects(projectIds: number[]) {
    if (projectIds.length === 0) return
    const projects = allProjects.value.filter(p => projectIds.includes(p.id))
    if (projects.length === 0) return

    isScanning.value = true
    tasks.value = []
    logs.value = []

    const name = batchName.value || `指定扫描 ${projects.length} 个项目 ${nowStamp()}`
    try {
      const projectKeys = projects.map(p => p.sv_name).join(',')
      const result = await invoke<{ batch_id: number; task_count: number }>('start_scan', {
        mode: scanMode.value,
        projectKey: projectKeys,
        concurrency: concurrency.value,
        batchName: name,
      })
      currentBatchId.value = result.batch_id
      addLog(`指定扫描 #${result.batch_id}: ${projects.length} 个项目`)
    } catch (e: any) {
      isScanning.value = false
      addLog(`❌ 启动失败: ${e}`)
      throw new Error(e)
    }
  }

  async function cancelScan() {
    await invoke('cancel_scan')
    isScanning.value = false
    addLog('⏹ 扫描已取消')
  }

  async function loadBatches() {
    const data = await invoke<ScanBatch[]>('get_scan_batches')
    batches.value = data
  }

  async function loadProjects() {
    const data = await invoke<ProjectInfo[]>('get_projects')
    allProjects.value = data
    projectOptions.value = data.map(p => ({
      label: `${p.sv_name} (${p.sys_name})`,
      value: p.id,
    }))
  }

  function initEventListeners() {
    listen('scan-progress', (event: any) => {
      const payload = event.payload as {
        task_id: number
        project: string
        status: string
        message: string
        count: number
      }
      const existing = tasks.value.find(t => t.id === payload.task_id)
      if (existing) {
        const prevStatus = existing.status
        existing.status = payload.status as any
        existing.message = payload.message
        existing.finding_count = payload.count
        if (prevStatus !== payload.status) {
          addLog(`${payload.project}: ${prevStatus} → ${payload.status} (${payload.count} findings)`)
        }
      } else {
        tasks.value.push({
          id: payload.task_id,
          project: payload.project,
          git_url: '',
          status: payload.status as any,
          finding_count: payload.count,
          message: payload.message,
        })
        addLog(`📋 ${payload.project}: ${payload.status}`)
      }
    })

    listen('scan-done', () => {
      isScanning.value = false
      addLog(`✅ 批次扫描完成，共发现 ${totalFindings.value} 条泄露`)
      loadBatches()
    })

    watch([tasks, runningTasks], () => {
      if (isScanning.value && tasks.value.length > 0 && runningTasks.value === 0) {
        isScanning.value = false
        addLog(`✅ 批次扫描完成，共发现 ${totalFindings.value} 条泄露`)
        loadBatches()
      }
    })
  }

  return {
    isScanning, batches, tasks, currentBatchId,
    scanMode, concurrency, projectFilter, batchName,
    logs, selectedProjectId, projectOptions, allProjects,
    pendingTasks, runningTasks, doneTasks, failedTasks, totalFindings, progressPct,
    enabledProjects, filteredScanProjects,
    startScan, startScanForProjects, startSingleProject, cancelScan, loadBatches, loadProjects, initEventListeners, addLog,
  }
})
