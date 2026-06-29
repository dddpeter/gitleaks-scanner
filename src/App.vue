<template>
  <n-config-provider :theme="darkMode ? darkTheme : null" :theme-overrides="currentOverrides" :locale="zhCN" :date-locale="dateZhCN">
    <n-message-provider>
      <n-dialog-provider>
        <n-notification-provider>
          <div :class="['app-root', { 'is-dark': darkMode }]">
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
                <n-layout-header bordered class="app-header">
                  <n-switch v-model:value="darkMode" size="small">
                    <template #checked><span class="switch-icon"><n-icon :size="18"><Moon /></n-icon></span></template>
                    <template #unchecked><span class="switch-icon sunny-icon"><n-icon :size="18"><Sunny /></n-icon></span></template>
                  </n-switch>
                </n-layout-header>
                <n-layout-content content-style="padding: 16px; overflow: auto">
                  <router-view />
                </n-layout-content>
              </n-layout>
            </n-layout>
          </div>
        </n-notification-provider>
      </n-dialog-provider>
    </n-message-provider>
  </n-config-provider>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, h, provide, watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import {
  NConfigProvider, NLayout, NLayoutSider, NLayoutHeader, NLayoutContent,
  NMenu, NSwitch, NMessageProvider, NDialogProvider, NNotificationProvider, NIcon, NSpace,
  darkTheme, zhCN, dateZhCN,
  type GlobalThemeOverrides,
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

const darkMode = ref(localStorage.getItem('theme') === 'dark')
provide('darkMode', darkMode)
watch(darkMode, v => localStorage.setItem('theme', v ? 'dark' : 'light'))
const collapsed = ref(false)

const lightOverrides: GlobalThemeOverrides = {
  common: {
    bodyColor: '#F5F7FA',
    cardColor: '#FFFFFF',
    modalColor: '#FFFFFF',
    popoverColor: '#FFFFFF',
    tableColor: '#F5F7FA',
    inputColor: '#FFFFFF',
    actionColor: '#FFFFFF',
    primaryColor: '#2080F0',
    primaryColorHover: '#4098FC',
    primaryColorPressed: '#1060C9',
    successColor: '#10B981',
    warningColor: '#F57C00',
    errorColor: '#D32F2F',
    infoColor: '#2080F0',
    borderColor: '#E5E7EB',
    dividerColor: '#E5E7EB',
    hoverColor: 'rgba(32,128,240,0.06)',
  },
}

const darkOverrides: GlobalThemeOverrides = {
  common: {
    bodyColor: '#0A0E14',
    cardColor: '#151B23',
    modalColor: '#151B23',
    popoverColor: '#151B23',
    tableColor: '#0D1117',
    inputColor: '#0D1117',
    actionColor: '#151B23',
    textColorBase: '#E2E8F0',
    textColor1: '#E2E8F0',
    textColor2: '#8B949E',
    textColor3: '#6B7280',
    primaryColor: '#00D4FF',
    primaryColorHover: '#33DDFF',
    primaryColorPressed: '#00A8CC',
    successColor: '#10B981',
    successColorHover: '#34D399',
    warningColor: '#FF6B35',
    warningColorHover: '#FF8F5E',
    errorColor: '#FF007A',
    errorColorHover: '#FF3393',
    infoColor: '#00D4FF',
    borderColor: '#2D3138',
    dividerColor: '#2D3138',
    hoverColor: 'rgba(0,212,255,0.06)',
    inputColorDisabled: '#0D1117',
  },
}

const currentOverrides = computed(() => darkMode.value ? darkOverrides : lightOverrides)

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

.app-root {
  background: #F5F7FA;
  min-height: 100vh;
}
.app-root.is-dark {
  background: #0A0E14;
}

.logo {
  height: 48px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 16px;
  font-weight: 700;
  border-bottom: 1px solid var(--n-border-color, #efeff5);
}
.logo-text { justify-content: center; }
.switch-icon { display: inline-flex; align-items: center; }
.sunny-icon { color: #f0a020; }

.app-header {
  height: 48px;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  padding: 0 20px;
}

.is-dark .n-layout-sider {
  background: #0D1117 !important;
  border-right-color: #2D3138 !important;
}
.is-dark .n-layout-header {
  background: #0D1117 !important;
  border-bottom-color: #2D3138 !important;
}
</style>
