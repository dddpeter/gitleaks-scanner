<template>
  <n-space vertical :size="16">
    <n-card title="系统设置" size="small">
      <n-form label-placement="left" label-width="140" :model="settings">
        <n-form-item label="扫描工作区">
          <n-input v-model:value="settings.scan_workspace" />
        </n-form-item>
        <n-form-item label="报告输出目录">
          <n-input v-model:value="settings.report_dir" />
        </n-form-item>
        <n-form-item label="SonarQube 路径">
          <n-input v-model:value="settings.sonar_scanner" />
        </n-form-item>
        <n-form-item label="Gitleaks 路径">
          <n-input v-model:value="settings.gitleaks_path" />
        </n-form-item>
        <n-form-item label="并发数">
          <n-input-number v-model:value="settings.concurrency" :min="1" :max="16" />
        </n-form-item>
        <n-form-item label="默认扫描模式">
          <n-select v-model:value="settings.default_mode" :options="modeOptions" filterable />
        </n-form-item>
        <n-form-item>
          <n-button type="primary" @click="saveSettings" size="small">
            <template #icon><n-icon><SaveOutline /></n-icon></template>保存设置
          </n-button>
        </n-form-item>
      </n-form>
    </n-card>

    <n-card title=".env 配置" size="small">
      <template #header-extra>
        <n-button size="small" @click="loadEnv">
          <template #icon><n-icon><RefreshOutline /></n-icon></template>重新加载
        </n-button>
      </template>

      <n-data-table :single-line="false" :columns="envColumns" :data="envVars" size="small" />
      <n-space style="margin-top: 12px">
        <n-input v-model:value="newEnvKey" placeholder="KEY" style="width: 160px" />
        <n-input v-model:value="newEnvValue" placeholder="VALUE" style="width: 300px" show-password-on="click" type="password" />
        <n-button type="primary" size="small" @click="addEnvVar">添加</n-button>
      </n-space>
    </n-card>
  </n-space>
</template>

<script setup lang="ts">
import { ref, onMounted, h } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  NSpace, NCard, NForm, NFormItem, NInput, NInputNumber,
  NSelect, NButton, NDataTable, NText, NIcon, useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { SaveOutline, RefreshOutline } from '@vicons/ionicons5'

const msg = useMessage()

const settings = ref({
  scan_workspace: '/works/scan_workspace',
  report_dir: '/works/scanner_report',
  sonar_scanner: '/data/devsoft/sonar-scanner-8.0.1.6346-linux-x64/bin/sonar-scanner',
  gitleaks_path: 'gitleaks',
  concurrency: 4,
  default_mode: 'full',
})

const modeOptions = [
  { label: '全量扫描 (git history)', value: 'full' },
  { label: '快速扫描 (--no-git)', value: 'no-git' },
]

const envVars = ref<{ key: string; value: string; sensitive: boolean }[]>([])
const newEnvKey = ref('')
const newEnvValue = ref('')

const SENSITIVE_KEYS = ['TOKEN', 'PASS', 'SECRET', 'KEY', 'PASSWORD']

const envColumns: DataTableColumns<any> = [
  { title: 'KEY', key: 'key', width: 180, render: (row) => h(NText, { code: true }, () => row.key) },
  {
    title: 'VALUE', key: 'value', ellipsis: true,
    render: (row) => row.sensitive ? h(NText, { code: true }, () => '••••••') : h(NText, { code: true }, () => row.value),
  },
  {
    title: '操作', key: 'actions', width: 60,
    render: (row) => h(NButton, { text: true, type: 'error', size: 'small', onClick: () => removeEnvVar(row.key) }, () => '删除'),
  },
]

async function fetchSettings() {
  try {
    const s: any = await invoke('get_settings')
    if (s) Object.assign(settings.value, s)
  } catch {}
}

async function saveSettings() {
  await invoke('save_settings', { settings: settings.value })
  msg.success('设置已保存')
}

async function loadEnv() {
  const data: Record<string, string> = await invoke('load_env_file')
  envVars.value = Object.entries(data).map(([key, value]) => ({
    key,
    value,
    sensitive: SENSITIVE_KEYS.some(s => key.toUpperCase().includes(s)),
  }))
}

async function addEnvVar() {
  if (!newEnvKey.value) { msg.warning('KEY 不能为空'); return }
  await invoke('save_env_var', { key: newEnvKey.value, value: newEnvValue.value })
  msg.success('已添加')
  newEnvKey.value = ''
  newEnvValue.value = ''
  await loadEnv()
}

async function removeEnvVar(key: string) {
  await invoke('delete_env_var', { key })
  await loadEnv()
}

onMounted(() => { fetchSettings(); loadEnv() })
</script>
