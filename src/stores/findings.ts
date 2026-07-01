import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface Finding {
  id: number
  task_id: number
  project_id: number
  batch_id: number
  rule_id: string
  severity: string
  file_path: string
  start_line: number
  end_line: number
  secret: string
  author: string
  commit_sha: string
  commit_date: string
  commit_msg: string
  entropy: number
  is_false_positive: number
  fp_rule: string
  reviewed: number
  created_at: string
  project_name: string
  git_url: string
  team_name: string | null
  diff: string
  assignee_id: number | null
  assignee_name: string | null
  assignee_email: string | null
  assigned_at: string | null
  assignment_note: string | null
  ai_confidence: string | null
  assignee_predicted: number | null
}

export interface TeamMember {
  id: number
  user_name: string
  nick_name: string
  dept_name: string
  email: string
}

export interface TeamDefault {
  id: number
  team_name: string
  assignee_id: number
  assignee_name: string | null
  assignee_email: string | null
  dept_name: string | null
  note: string
  updated_at: string | null
}

export const useFindingsStore = defineStore('findings', () => {
  const findings = ref<Finding[]>([])
  const loading = ref(false)
  const selectedRowKeys = ref<number[]>([])
  const filterSeverity = ref<string | null>(null)
  const filterStatus = ref<string | null>(null)
  const filterProject = ref<string | null>(null)
  const filterBatchId = ref<number | null>(null)
  const filterKeyword = ref('')
  const filterAuthor = ref<string | null>(null)
  const filterTeam = ref<string | null>(null)
  const totalCount = ref(0)

  const filteredFindings = computed(() => {
    let result = findings.value
    if (filterSeverity.value) {
      result = result.filter(f => f.severity === filterSeverity.value)
    }
    if (filterStatus.value) {
      const st = filterStatus.value
      if (st === 'false_positive') {
        result = result.filter(f => f.is_false_positive === 1)
      } else if (st === 'confirmed') {
        result = result.filter(f => f.reviewed === 1 && f.is_false_positive === 0)
      } else if (st === 'pending') {
        result = result.filter(f => f.reviewed === 0 && f.is_false_positive === 0)
      }
    }
    if (filterProject.value) {
      result = result.filter(f => f.project_name === filterProject.value)
    }
    if (filterBatchId.value) {
      result = result.filter(f => f.batch_id === filterBatchId.value)
    }
    if (filterAuthor.value) {
      result = result.filter(f => f.author === filterAuthor.value)
    }
    if (filterTeam.value) {
      if (filterTeam.value === '__unassigned__') {
        result = result.filter(f => !f.team_name)
      } else {
        result = result.filter(f => f.team_name === filterTeam.value)
      }
    }
    if (filterKeyword.value) {
      const kw = filterKeyword.value.toLowerCase()
      result = result.filter(f =>
        f.rule_id.toLowerCase().includes(kw) ||
        f.file_path.toLowerCase().includes(kw) ||
        (f.secret && f.secret.toLowerCase().includes(kw)) ||
        (f.author && f.author.toLowerCase().includes(kw)) ||
        (f.commit_sha && f.commit_sha.toLowerCase().includes(kw)) ||
        (f.commit_msg && f.commit_msg.toLowerCase().includes(kw)) ||
        (f.project_name && f.project_name.toLowerCase().includes(kw)) ||
        (f.team_name && f.team_name.toLowerCase().includes(kw))
      )
    }
    return result
  })

  const severityCounts = computed(() => {
    const counts: Record<string, number> = { high: 0, medium: 0, low: 0 }
    for (const f of findings.value) {
      if (!f.is_false_positive) {
        const sev = f.severity || 'low'
        counts[sev] = (counts[sev] || 0) + 1
      }
    }
    return counts
  })

  const projectOptions = computed(() => {
    const names = [...new Set(findings.value.map(f => f.project_name).filter(Boolean))].sort()
    return names.map(n => ({ label: n, value: n }))
  })
  const authorOptions = computed(() => {
    const names = [...new Set(findings.value.map(f => f.author).filter(Boolean))].sort()
    return names.map(n => ({ label: n, value: n }))
  })
  const teamOptions = computed(() => {
    const names = [...new Set(findings.value.map(f => f.team_name).filter((n): n is string => !!n))].sort()
    const options = names.map(n => ({ label: n, value: n }))
    const hasUnassigned = findings.value.some(f => !f.team_name)
    if (hasUnassigned) {
      options.unshift({ label: '未分配', value: '__unassigned__' })
    }
    return options
  })

  const batchOptions = computed(() => allBatches.value.map(b => ({
    label: `${b.batch_name} (${b.status})`,
    value: b.id,
  })))

  const allBatches = ref<Array<{ id: number; batch_name: string; status: string }>>([])

  async function loadBatches() {
    try {
      allBatches.value = await invoke('get_scan_batches')
    } catch { /* ignore */ }
  }

  // ============ Assignments ============
  const teamMembers = ref<TeamMember[]>([])

  async function loadTeamMembers() {
    try {
      teamMembers.value = await invoke<TeamMember[]>('list_team_members_with_email')
    } catch (e) {
      console.error('loadTeamMembers failed:', e)
    }
  }

  async function assignFinding(findingId: number, assigneeId: number, note: string, assignedBy: string) {
    await invoke('assign_finding_cmd', { findingId, assigneeId, note, assignedBy })
    const f = findings.value.find(f => f.id === findingId)
    if (f) {
      const m = teamMembers.value.find(m => m.id === assigneeId)
      if (m) {
        f.assignee_id = m.id
        f.assignee_name = m.nick_name
        f.assignee_email = m.email
        f.assignment_note = note
        f.assigned_at = new Date().toISOString().replace('T', ' ').slice(0, 19)
      }
    }
  }

  async function batchAssignFindings(findingIds: number[], assigneeId: number, note: string, mode: string, assignedBy: string) {
    const count = await invoke<number>('batch_assign_findings_cmd', { findingIds, assigneeId, note, assignedBy, mode })
    const m = teamMembers.value.find(m => m.id === assigneeId)
    const assignedAt = new Date().toISOString().replace('T', ' ').slice(0, 19)
    for (const id of findingIds) {
      const f = findings.value.find(f => f.id === id)
      if (f && m) {
        if (mode === 'unassigned' && f.assignee_id) continue  // skip if already assigned
        f.assignee_id = m.id
        f.assignee_name = m.nick_name
        f.assignee_email = m.email
        f.assignment_note = note
        f.assigned_at = assignedAt
      }
    }
    return count
  }

  async function unassignFinding(findingId: number) {
    await invoke('unassign_finding_cmd', { findingId })
    const f = findings.value.find(f => f.id === findingId)
    if (f) {
      f.assignee_id = null
      f.assignee_name = null
      f.assignee_email = null
      f.assignment_note = null
      f.assigned_at = null
    }
  }

  async function exportAssignmentsXlsx(saveDir: string, batchId: number): Promise<string[]> {
    return await invoke<string[]>('export_assignments_xlsx', { saveDir, batchId })
  }

  async function batchAutoAssign(batchId: number, overwrite = false): Promise<{ assigned: number }> {
    return await invoke<{ assigned: number }>('batch_auto_assign', { batchId, overwrite })
  }

  async function loadTeamDefaults(): Promise<TeamDefault[]> {
    return await invoke<TeamDefault[]>('list_team_defaults')
  }

  async function upsertTeamDefault(teamName: string, assigneeId: number, note?: string): Promise<void> {
    await invoke('upsert_team_default', { teamName, assigneeId, note: note || '' })
  }

  async function deleteTeamDefault(teamName: string): Promise<void> {
    await invoke('delete_team_default', { teamName })
  }

  async function loadFindings(batchId?: number) {
    loading.value = true
    if (batchId) filterBatchId.value = batchId
    await loadBatches()
    try {
      const data = await invoke<{ data: Finding[]; total: number }>('get_findings', {
        page: 1,
        pageSize: 10000,
        severity: null,
        projectId: null,
        ruleId: null,
        status: null,
        keyword: null,
        batchId: batchId || null,
      })
      findings.value = data.data || []
      totalCount.value = data.total || 0
    } finally {
      loading.value = false
    }
  }

  async function batchMarkFalsePositive(ids: number[]) {
    await invoke('batch_mark_fp', { ids, status: 'false_positive', fpRule: null })
    for (const id of ids) {
      const f = findings.value.find(f => f.id === id)
      if (f) {
        f.is_false_positive = 1
        f.reviewed = 1
      }
    }
  }

  async function updateFindingStatus(id: number, status: string) {
    await invoke('batch_mark_fp', { ids: [id], status, fpRule: null })
    const f = findings.value.find(f => f.id === id)
    if (f) {
      if (status === 'false_positive') {
        f.is_false_positive = 1
        f.reviewed = 1
      } else if (status === 'confirmed') {
        f.is_false_positive = 0
        f.reviewed = 1
      }
    }
  }

  async function updateFindingTeam(id: number, teamName: string) {
    await invoke('update_finding_team', { id, teamName })
    const finding = findings.value.find(f => f.id === id)
    const projectId = finding?.project_id
    if (projectId !== undefined) {
      for (const f of findings.value) {
        if (f.project_id === projectId) {
          f.team_name = teamName || null
        }
      }
    }
  }

  return {
    findings, loading, selectedRowKeys,
    filterSeverity, filterStatus, filterProject, filterBatchId, filterKeyword,
    filterAuthor, filterTeam,
    totalCount, filteredFindings, severityCounts, projectOptions, batchOptions,
    authorOptions, teamOptions,
    loadFindings, loadBatches, batchMarkFalsePositive, updateFindingStatus, updateFindingTeam,
    teamMembers, loadTeamMembers, assignFinding, batchAssignFindings, unassignFinding, exportAssignmentsXlsx,
    loadTeamDefaults, upsertTeamDefault, deleteTeamDefault, batchAutoAssign,
  }
})
