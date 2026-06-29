<template>
  <n-config-provider :theme="darkMode ? darkTheme : null" :locale="zhCN" :date-locale="dateZhCN">
    <n-message-provider>
      <n-dialog-provider>
        <n-notification-provider>
          <n-layout has-sider style="height: 100vh">
            <n-layout-sider
              bordered
              :width="220"
              :collapsed-width="64"
              collapse-mode="width"
              :collapsed="collapsed"
              show-trigger
              @collapse="collapsed = true"
              @expand="collapsed = false"
            >
              <div class="logo">
                <n-space v-if="!collapsed" :size="6" align="center" class="logo-text">
                  <n-icon :size="20"><ShieldOutline /></n-icon>
                  <span>Gitleaks Scanner</span>
                </n-space>
                <n-icon v-else :size="22"><ShieldOutline /></n-icon>
              </div>
              <n-menu
                :collapsed="collapsed"
                :collapsed-width="64"
                :collapsed-icon-size="22"
                :options="menuOptions"
                :value="currentRoute"
                @update:value="handleMenuSelect"
              />
            </n-layout-sider>
            <n-layout>
              <n-layout-header bordered style="height: 48px; display: flex; align-items: center; justify-content: flex-end; padding: 0 20px">
                <n-switch v-model:value="darkMode" size="small">
                  <template #checked><span class="switch-icon"><n-icon :size="18"><Moon /></n-icon></span></template>
                  <template #unchecked><span class="switch-icon" style="color: #f0a020"><n-icon :size="18"><Sunny /></n-icon></span></template>
                </n-switch>
              </n-layout-header>
              <n-layout-content content-style="padding: 16px; overflow: auto">
                <router-view />
              </n-layout-content>
            </n-layout>
          </n-layout>
        </n-notification-provider>
      </n-dialog-provider>
    </n-message-provider>
  </n-config-provider>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h, provide } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import {
  NConfigProvider, NLayout, NLayoutSider, NLayoutHeader, NLayoutContent,
  NMenu, NSwitch, NMessageProvider, NDialogProvider, NNotificationProvider, NIcon, NSpace,
  darkTheme, zhCN, dateZhCN,
} from 'naive-ui'
import type { MenuOption } from 'naive-ui'
import {
  ShieldOutline, Moon, Sunny,
  GridOutline, FolderOutline, SpeedometerOutline,
  SearchOutline, FilterOutline, GitCompareOutline,
  DocumentTextOutline, SettingsOutline,
} from '@vicons/ionicons5'
import { useScannerStore } from './stores/scanner'

function renderIcon(icon: any) {
  return () => h(NIcon, null, { default: () => h(icon) })
}

const router = useRouter()
const route = useRoute()
const scannerStore = useScannerStore()

const darkMode = ref(false)
provide('darkMode', darkMode)
const collapsed = ref(false)

const currentRoute = computed(() => route.name as string)

const menuOptions: MenuOption[] = [
  { label: '仪表盘', key: 'Dashboard', icon: renderIcon(GridOutline) },
  { label: '项目管理', key: 'Projects', icon: renderIcon(FolderOutline) },
  { label: '扫描管理', key: 'Scan', icon: renderIcon(SpeedometerOutline) },
  { label: '泄露发现', key: 'Findings', icon: renderIcon(SearchOutline) },
  { label: '误报管理', key: 'FalsePositives', icon: renderIcon(FilterOutline) },
  { label: '历史对比', key: 'History', icon: renderIcon(GitCompareOutline) },
  { label: '报告导出', key: 'Reports', icon: renderIcon(DocumentTextOutline) },
  { type: 'divider', key: 'd1' },
  { label: '设置', key: 'Settings', icon: renderIcon(SettingsOutline) },
]

function handleMenuSelect(key: string) {
  router.push({ name: key })
}

onMounted(() => {
  scannerStore.initEventListeners()
})
</script>

<style>
html, body { margin: 0; padding: 0; font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei', sans-serif; }
.logo { height: 48px; display: flex; align-items: center; justify-content: center; font-size: 16px; font-weight: 700; border-bottom: 1px solid var(--n-border-color, #efeff5); }
.logo-text { justify-content: center; }
.switch-icon { display: inline-flex; align-items: center; }
</style>
