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

    <n-card title="代码平台凭据配置" size="small" id="gitlab-section">
      <n-alert type="info" style="margin-bottom: 16px">
        每个平台独立配置凭据，扫描私有仓库时按仓库地址自动匹配对应平台（no-git 克隆用）。点击下方任意卡片可编辑该平台的凭据。配置目录：{{ envCheck.config_dir }}
      </n-alert>
      <div class="cred-cards">
        <n-card
          v-for="p in platformOptions"
          :key="p.value"
          size="small"
          hoverable
          :class="['cred-card', cardCred(p.value).isSet ? 'cred-card--set' : 'cred-card--unset']"
          @click="openCredEditor(p.value as PlatformId)"
        >
            <div class="cred-card__head">
              <span class="cred-card__icon">{{ p.label.split(' ')[0] }}</span>
              <n-tag :type="cardCred(p.value).isSet ? 'success' : 'default'" size="small" round>
                {{ cardCred(p.value).isSet ? '已配置' : '未配置' }}
              </n-tag>
            </div>
            <div class="cred-card__name">{{ p.label.split(' ').slice(1).join(' ') }}</div>
            <div class="cred-card__meta">
              <template v-if="cardCred(p.value).isSet">
                <div class="cred-card__line">用户：{{ cardCred(p.value).user || '-' }}</div>
                <div class="cred-card__line">地址：{{ cardCred(p.value).url || cardDefaultUrl(p.value) }}</div>
              </template>
              <template v-else>
                <div class="cred-card__line cred-card__line--muted">点击配置 {{ PLATFORM_LABELS[p.value] }} 凭据</div>
              </template>
            </div>
          </n-card>
      </div>

      <n-space style="margin-top: 12px" align="center">
        <n-text depth="3" style="font-size: 12px">绕过系统代理：</n-text>
        <n-switch v-model:value="gitNoProxy" @update:value="saveGitNoProxy" size="small" />
        <n-text depth="3" style="font-size: 12px">测试连接与企业内网平台建议开启</n-text>
      </n-space>

      <!-- 编辑弹窗 -->
      <n-modal
        v-model:show="editorVisible"
        preset="card"
        :title="`编辑${platformLabel}凭据`"
        style="width: 520px; max-width: 92vw"
        :mask-closable="false"
        @after-leave="onEditorClose"
      >
        <n-form label-placement="left" label-width="120" :model="editorForm">
          <n-form-item label="用户名" required>
            <n-input v-model:value="editorForm.user" :placeholder="`请输入 ${platformLabel} 用户名`" />
          </n-form-item>
          <n-form-item label="密码 / Token" required>
            <n-input v-model:value="editorForm.token" placeholder="请输入 Personal Access Token / App Password" show-password-on="click" type="password" />
            <template #extra>{{ tokenHint }}</template>
          </n-form-item>
          <n-form-item label="平台地址">
            <n-input v-model:value="editorForm.url" :placeholder="urlPlaceholder" />
            <template #extra>{{ editorPlatform === 'other' ? '必填，扫描时按此地址匹配仓库（例如 https://git.internal.com）' : `可选，留空默认 ${defaultUrl}` }}</template>
          </n-form-item>
          <n-form-item v-if="gitTestResult">
            <n-text :type="gitTestOk ? 'success' : 'error'">{{ gitTestResult }}</n-text>
          </n-form-item>
        </n-form>
        <template #footer>
          <n-space justify="space-between" align="center" style="width: 100%">
            <n-popconfirm v-if="cardCred(editorPlatform).isSet" @positive-click="clearGitCredentials">
              <template #trigger>
                <n-button size="small" type="error" ghost>清除该平台凭据</n-button>
              </template>
              确认清除 {{ platformLabel }} 的凭据？此操作不可撤销。
            </n-popconfirm>
            <n-text v-else depth="3" style="font-size: 12px">该平台尚未配置凭据</n-text>
            <n-space>
              <n-button @click="testGitConnection" :loading="testingGit" size="small">测试连接</n-button>
              <n-button type="primary" @click="saveGitCredentials" size="small">
                <template #icon><n-icon><SaveOutline /></n-icon></template>保存凭据
              </n-button>
            </n-space>
          </n-space>
        </template>
      </n-modal>
    </n-card>

    <n-card title="AI 模型配置（用于预分析）" size="small">
      <n-form label-placement="left" label-width="160" :model="aiSettings">
        <n-form-item label="API 端点">
          <n-input v-model:value="aiSettings.ai_api_base_url" placeholder="https://api.groq.com/openai/v1" />
        </n-form-item>
        <n-form-item label="模型名称">
          <n-input v-model:value="aiSettings.ai_model" placeholder="llama-3.3-70b-versatile" />
        </n-form-item>
        <n-form-item label="API Key">
          <n-input v-model:value="aiSettings.ai_api_key" placeholder="sk-..." show-password-on="click" type="password" />
        </n-form-item>
        <n-form-item label="绕过系统代理">
          <n-switch v-model:value="aiSettings.ai_no_proxy" />
          <n-text depth="3" style="margin-left: 12px">内网网关建议开启，避免被外网代理拦截导致超时</n-text>
        </n-form-item>
        <n-form-item>
          <n-space>
            <n-button type="primary" @click="saveAiSettings" size="small">
              <template #icon><n-icon><SaveOutline /></n-icon></template>保存
            </n-button>
            <n-button @click="testAiConnection" :loading="testingAi" size="small">
              测试连接
            </n-button>
          </n-space>
        </n-form-item>
        <n-form-item v-if="aiTestResult">
          <n-text :type="aiTestOk ? 'success' : 'error'">{{ aiTestResult }}</n-text>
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

    <n-card title="示例数据" size="small">
      <n-space align="center">
        <n-button type="primary" size="small" @click="loadDemoData" :loading="loadingDemo">
          <template #icon><n-icon><DownloadOutline /></n-icon></template>加载示例数据
        </n-button>
        <n-text depth="3">
          向空数据库注入示例项目、扫描批次与约 40 条泄露发现（覆盖各严重度、误报、AI 预测、团队分配），便于快速体验各页面。仅对无 findings 的数据库生效，绝不覆盖真实数据。
        </n-text>
      </n-space>
    </n-card>

    <n-alert type="info" style="margin-top: 4px">
      团队成员与团队默认负责人配置已迁移至左侧菜单「团队管理」页面。
    </n-alert>
  </n-space>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  NSpace, NCard, NForm, NFormItem, NInput, NInputNumber,
  NSelect, NButton, NDataTable, NText, NIcon, useMessage, NTag, NPopconfirm, NSwitch,
  NModal, NAlert, NEmpty,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { SaveOutline, RefreshOutline, DownloadOutline } from '@vicons/ionicons5'

const msg = useMessage()

const loadingDemo = ref(false)

async function loadDemoData() {
  loadingDemo.value = true
  try {
    const result = await invoke<{ projects: number; batches: number; findings: number }>('load_demo_data')
    msg.success(`已加载示例数据：${result.projects} 个项目、${result.batches} 个批次、${result.findings} 条发现。请刷新各页面查看。`)
  } catch (err: any) {
    msg.error(`加载失败：${err}`)
  } finally {
    loadingDemo.value = false
  }
}

const aiSettings = ref({
  ai_api_base_url: '',
  ai_model: '',
  ai_api_key: '',
  ai_no_proxy: true,
})
const testingAi = ref(false)
const aiTestResult = ref('')
const aiTestOk = ref(false)

const envCheck = ref({ git: true, gitleaks: true, token_set: true, config_dir: '' })

const settings = ref({
  scan_workspace: '',
  report_dir: '',
  sonar_scanner: '',
  gitleaks_path: 'gitleaks',
  concurrency: 4,
  default_mode: 'full',
})

// ========== 代码平台凭据（多平台独立，卡片 + 弹窗编辑） ==========
//
// 五个平台各自维护一组 { user, token, url }，以卡片网格展示状态；
// 点击任一卡片打开弹窗编辑该平台凭据。弹窗内是一个独立的 editorForm
// 副本，仅在「保存凭据」时写回 credsByPlatform 并落盘，避免半编辑状态
// 污染卡片展示或其它平台。

type PlatformId = 'gitlab' | 'github' | 'gitee' | 'bitbucket' | 'other'
interface PlatformCred { user: string; token: string; url: string }
type CredMap = Record<string, PlatformCred>

const emptyCred = (): PlatformCred => ({ user: '', token: '', url: '' })

const platformOptions = [
  { label: '🦊 GitLab', value: 'gitlab' },
  { label: '🐙 GitHub', value: 'github' },
  { label: '🧡 Gitee', value: 'gitee' },
  { label: '🪣 Bitbucket', value: 'bitbucket' },
  { label: '⚙️ 其他平台', value: 'other' },
]

const PLATFORM_LABELS: Record<string, string> = {
  gitlab: 'GitLab', github: 'GitHub', gitee: 'Gitee', bitbucket: 'Bitbucket', other: '自定义平台',
}
const PLATFORM_DEFAULT_URL: Record<string, string> = {
  gitlab: 'https://gitlab.com',
  github: 'https://github.com',
  gitee: 'https://gitee.com',
  bitbucket: 'https://bitbucket.org',
  other: '',
}
const PLATFORM_TOKEN_HINT: Record<string, string> = {
  gitlab: '必填，建议使用具有 read_repository 权限的 Personal Access Token',
  github: '必填，需包含 repo 权限（ghp_...）',
  gitee: '必填，需在 Gitee 个人设置中生成 Access Token',
  bitbucket: '必填，需在 Bitbucket 账户设置中生成 App Password',
  other: '必填，用于 HTTP Basic Auth 克隆私有仓库',
}

const credsByPlatform = ref<CredMap>({ gitlab: emptyCred() })
const editorVisible = ref(false)
const editorPlatform = ref<PlatformId>('gitlab')
// 弹窗内的编辑副本；openCredEditor 时从对应平台快照拷入，保存时才回写。
const editorForm = ref<PlatformCred>(emptyCred())
const testingGit = ref(false)
const gitTestResult = ref('')
const gitTestOk = ref(false)
const gitNoProxy = ref(true)

// 卡片读取的凭据（带 isSet 便捷判断）；未在 map 中时返回空对象，不污染 map。
function cardCred(platform: string): PlatformCred & { isSet: boolean } {
  const c = credsByPlatform.value[platform] || emptyCred()
  return { ...c, isSet: !!(c.user && c.token) }
}
function cardDefaultUrl(platform: string): string {
  return PLATFORM_DEFAULT_URL[platform] || ''
}

const platformLabel = computed(() => PLATFORM_LABELS[editorPlatform.value] || editorPlatform.value)
const defaultUrl = computed(() => PLATFORM_DEFAULT_URL[editorPlatform.value] || '')
const urlPlaceholder = computed(() =>
  editorPlatform.value === 'other'
    ? 'https://your-git-server.com（必填）'
    : `${defaultUrl.value}（可选）`,
)
const tokenHint = computed(() => PLATFORM_TOKEN_HINT[editorPlatform.value] || '')

function openCredEditor(platform: PlatformId) {
  editorPlatform.value = platform
  const c = credsByPlatform.value[platform] || emptyCred()
  // 深拷贝，弹窗内的编辑不影响卡片展示直到显式保存。
  editorForm.value = { user: c.user, token: c.token, url: c.url }
  gitTestResult.value = ''
  gitTestOk.value = false
  editorVisible.value = true
}

// 弹窗关闭后清掉测试结果，避免下次打开其它平台时残留旧消息。
function onEditorClose() {
  gitTestResult.value = ''
  gitTestOk.value = false
}

async function fetchGitCredentials() {
  try {
    const data: any = await invoke('get_git_credentials')
    // data: { [platform]: { user, token, url } }
    const map: CredMap = {}
    for (const p of Object.keys(PLATFORM_LABELS)) {
      const c = data?.[p]
      map[p] = c ? { user: c.user || '', token: c.token || '', url: c.url || '' } : emptyCred()
    }
    credsByPlatform.value = map
  } catch {}
}

async function fetchGitNoProxy() {
  try {
    const s: any = await invoke('get_settings')
    const v = s?.git_no_proxy
    gitNoProxy.value = v !== 'false' && v !== false && v !== '0'
  } catch {}
}

async function saveGitNoProxy(v: boolean) {
  try {
    await invoke('save_settings', { settings: { git_no_proxy: v } })
  } catch (e: any) {
    msg.error('保存失败: ' + (e.message || e))
  }
}

function credPayload() {
  const c = editorForm.value
  return {
    platform: editorPlatform.value,
    user: c.user,
    token: c.token,
    url: c.url || '',
  }
}

async function saveGitCredentials() {
  const c = editorForm.value
  if (!c.user || !c.token) {
    msg.warning('用户名和密码/Token 均为必填项')
    return
  }
  if (editorPlatform.value === 'other' && !c.url) {
    msg.warning('自定义平台必须填写平台地址（用于匹配仓库主机）')
    return
  }
  try {
    await invoke('save_git_credentials', { credentials: credPayload() })
    // 回写本地缓存，卡片状态即时更新。
    credsByPlatform.value[editorPlatform.value] = { ...c }
    msg.success(`${platformLabel.value} 凭据已保存`)
    await fetchEnvCheck()
    editorVisible.value = false
  } catch (e: any) {
    msg.error('保存失败: ' + (e.message || e))
  }
}

async function testGitConnection() {
  const c = editorForm.value
  if (!c.user || !c.token) {
    gitTestResult.value = '请先填写用户名和 Token'
    gitTestOk.value = false
    return
  }
  if (editorPlatform.value === 'other' && !c.url) {
    gitTestResult.value = '自定义平台必须填写平台地址后才能测试'
    gitTestOk.value = false
    return
  }
  // 测试连接直接把表单内的凭据透传给后端，不落盘 ——
  // 避免用一个错误的 token 覆盖已保存的好凭据。
  testingGit.value = true
  gitTestResult.value = ''
  try {
    const result: any = await invoke('test_git_connection', { credentials: credPayload() })
    gitTestResult.value = result.message || '连接成功'
    gitTestOk.value = result.ok ?? false
  } catch (e: any) {
    gitTestResult.value = '连接失败: ' + (e.message || String(e))
    gitTestOk.value = false
  } finally {
    testingGit.value = false
  }
}

async function clearGitCredentials() {
  try {
    await invoke('clear_git_credentials', { platform: editorPlatform.value })
    credsByPlatform.value[editorPlatform.value] = emptyCred()
    msg.success(`已清除 ${platformLabel.value} 凭据`)
    await fetchEnvCheck()
    editorVisible.value = false
  } catch (e: any) {
    msg.error('清除失败: ' + (e.message || e))
  }
}

const modeOptions = [
  { label: '全量扫描 (git history)', value: 'full' },
  { label: '快速扫描 (--no-git)', value: 'no-git' },
]

const envVars = ref<{ key: string; value: string; sensitive: boolean }[]>([])
const newEnvKey = ref('')
const newEnvValue = ref('')

const SENSITIVE_KEYS = ['TOKEN', 'PASS', 'SECRET', 'KEY', 'PASSWORD']

// 凭据键由专门的凭据卡片管理，不在此处的通用 .env 编辑器展示/编辑。
const GIT_CRED_KEYS = new Set([
  'GIT_USER', 'GIT_TOKEN', 'GIT_URL', 'GIT_PLATFORM', 'GIT_PLATFORM_NAME',
  'GITLAB_USER', 'GITLAB_TOKEN', 'GITLAB_URL',
  'GITHUB_USER', 'GITHUB_TOKEN', 'GITHUB_URL',
  'GITEE_USER', 'GITEE_TOKEN', 'GITEE_URL',
  'BITBUCKET_USER', 'BITBUCKET_TOKEN', 'BITBUCKET_URL',
  'OTHER_USER', 'OTHER_TOKEN', 'OTHER_URL',
])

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

// 检测 git/gitleaks 是否可用、是否已配置凭据，并取回配置目录用于凭据卡片提示。
async function fetchEnvCheck() {
  try {
    const r: any = await invoke('check_environment')
    if (r) envCheck.value = r
  } catch {}
}

async function fetchAiSettings() {
  try {
    const s: any = await invoke('get_settings')
    if (!s) return
    if (s.ai_api_base_url) aiSettings.value.ai_api_base_url = s.ai_api_base_url
    if (s.ai_model) aiSettings.value.ai_model = s.ai_model
    if (s.ai_api_key) aiSettings.value.ai_api_key = s.ai_api_key
    aiSettings.value.ai_no_proxy = s.ai_no_proxy !== 'false' && s.ai_no_proxy !== false
  } catch {}
}

async function saveAiSettings() {
  try {
    await invoke('save_settings', {
      settings: {
        ai_api_base_url: aiSettings.value.ai_api_base_url,
        ai_model: aiSettings.value.ai_model,
        ai_api_key: aiSettings.value.ai_api_key,
        ai_no_proxy: aiSettings.value.ai_no_proxy,
      }
    })
    msg.success('AI 配置已保存')
  } catch (e: any) {
    msg.error('保存失败: ' + (e.message || e))
  }
}

async function testAiConnection() {
  if (!aiSettings.value.ai_api_base_url || !aiSettings.value.ai_api_key) {
    aiTestResult.value = '请先填写 API 端点和 API Key'
    aiTestOk.value = false
    return
  }
  testingAi.value = true
  aiTestResult.value = ''
  try {
    // 先保存配置，确保后端读到最新值（端点/Key/代理开关）
    await invoke('save_settings', {
      settings: {
        ai_api_base_url: aiSettings.value.ai_api_base_url,
        ai_model: aiSettings.value.ai_model,
        ai_api_key: aiSettings.value.ai_api_key,
        ai_no_proxy: aiSettings.value.ai_no_proxy,
      }
    })
    const result: any = await invoke('test_ai_connection')
    const list = (result.models || []) as string[]
    const shown = list.slice(0, 5).join(', ')
    aiTestResult.value = `连接成功，可用模型 ${result.count} 个` + (shown ? `（${shown}${result.count > 5 ? ' …' : ''}）` : '')
    aiTestOk.value = true
  } catch (e: any) {
    aiTestResult.value = '连接失败: ' + (e.message || String(e))
    aiTestOk.value = false
  } finally {
    testingAi.value = false
  }
}

async function saveSettings() {
  await invoke('save_settings', { settings: settings.value })
  msg.success('设置已保存')
}

async function loadEnv() {
  const data: Record<string, string> = await invoke('load_env_file')
  envVars.value = Object.entries(data)
    // 凭据键由上方「代码平台凭据配置」卡片统一管理，避免两个入口互相覆盖。
    .filter(([key]) => !GIT_CRED_KEYS.has(key.toUpperCase()))
    .map(([key, value]) => ({
      key,
      value,
      sensitive: SENSITIVE_KEYS.some(s => key.toUpperCase().includes(s)),
    }))
}

async function addEnvVar() {
  if (!newEnvKey.value) { msg.warning('KEY 不能为空'); return }
  if (GIT_CRED_KEYS.has(newEnvKey.value.toUpperCase())) {
    msg.warning('代码平台凭据请在上方「代码平台凭据配置」卡片中维护')
    return
  }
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

onMounted(() => { fetchSettings(); fetchAiSettings(); loadEnv(); fetchEnvCheck(); fetchGitCredentials(); fetchGitNoProxy() })
</script>

<style scoped>
/* 卡片容器：flex 横向排列，定宽卡片超出容器宽度自动折行。 */
.cred-cards {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}
.cred-cards > :deep(.n-card) {
  flex: 0 0 200px;
  width: 200px;
}
.cred-card {
  cursor: pointer;
  transition: border-color 0.2s, box-shadow 0.2s;
}
.cred-card:hover {
  border-color: var(--primary-color, #18a058);
}
.cred-card__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}
.cred-card__icon {
  font-size: 20px;
  line-height: 1;
}
.cred-card__name {
  font-weight: 600;
  font-size: 15px;
  margin-bottom: 6px;
}
.cred-card__meta {
  font-size: 12px;
}
.cred-card__line {
  color: var(--text-color-3, #909399);
  line-height: 1.6;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cred-card__line--muted {
  font-style: italic;
}
.cred-card--set {
  border-left: 3px solid var(--primary-color, #18a058);
}
.cred-card--unset {
  border-left: 3px solid var(--divider-color, #dcdfe6);
}
</style>
