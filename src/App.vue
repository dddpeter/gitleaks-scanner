<template>
  <n-config-provider :theme="darkMode ? darkTheme : null" :theme-overrides="currentOverrides" :locale="zhCN" :date-locale="dateZhCN">
    <n-notification-provider>
      <n-dialog-provider>
        <n-message-provider>
          <MessageBridge>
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
          </MessageBridge>
        </n-message-provider>
      </n-dialog-provider>
    </n-notification-provider>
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
import MessageBridge from './components/MessageBridge.vue'
import brandCss from './styles/brand-tokens.css?inline'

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
    bodyColor: '#FAF6EFFF',       // beige 作为页面底色
    cardColor: '#FFFFFF',
    modalColor: '#FFFFFF',
    popoverColor: '#FFFFFF',
    tableColor: '#FAF6EFFF',
    tableColorStriped: '#F5EFD7FF',
    inputColor: '#FFFFFF',
    inputColorDisabled: '#F0F2F5',
    actionColor: '#FFFFFF',

    // 质感：统一圆角 12px（卡片、按钮、输入）
    borderRadius: '10px',
    borderRadiusSmall: '6px',

    // 质感：磨砂阴影（品牌色 azure 系）
    boxShadow1: '0 1px 2px rgba(0, 78, 137, 0.04), 0 2px 8px rgba(0, 78, 137, 0.06)',
    boxShadow2: '0 4px 12px rgba(0, 78, 137, 0.08), 0 8px 24px rgba(0, 78, 137, 0.06)',
    boxShadow3: '0 8px 24px rgba(0, 78, 137, 0.12), 0 16px 48px rgba(0, 78, 137, 0.08)',

    // 品牌色系：Steel Azure 为主 + Baltic Blue 副（maintainer 2026-06-29 17:06 钦定）
    primaryColor: '#004E89',         // steel-azure 主色
    primaryColorHover: '#1A659E',    // baltic-blue 副主色
    primaryColorPressed: '#003A6A',  // 深沉
    primaryColorSuppl: '#1A659E',

    successColor: '#10B981',
    successColorHover: '#34D399',
    successColorSuppl: '#059669',

    // 高警示 Warning：atomic-tangerine 橙（maintainer强调“更警示”）
    warningColor: '#FF6B35',
    warningColorHover: '#FF8559',
    warningColorSuppl: '#E55A24',

    // 最高警示 Error：红依然走 red-600（警示红色不可以被品牌色覆盖）
    errorColor: '#DC2626',
    errorColorHover: '#EF4444',
    errorColorSuppl: '#B91C1C',

    // 副色：peach-glow 柔橙（边框/次要信息）
    infoColor: '#1A659E',
    infoColorSuppl: '#004E89',

    textColorBase: '#1F2937',
    textColor1: '#1F2937',
    textColor2: '#6B7280',
    textColor3: '#9CA3AF',

    borderColor: '#F7C59F',         // peach-glow 作边框，柔和
    dividerColor: '#EFEFD0',
    hoverColor: 'rgba(0, 78, 137, 0.08)',
  },
}

const darkOverrides: GlobalThemeOverrides = {
  common: {
    bodyColor: '#0A1929',          // 深钢蓝作底
    cardColor: '#0F2540',
    modalColor: '#0F2540',
    popoverColor: '#0F2540',
    tableColor: '#0F2540',
    inputColor: '#0F2540',
    actionColor: '#0F2540',
    // 暗色模式文字色阶（A 方案 · 2026-06-29 17:28 · maintainer拍板）
    // 之前只设了 1~3，Naive UI 内部 textColor4/5 落到默认 #484F58（接近背景 #0F2540）→ 看不到
    // 现在用类型允许的 1~3 + 冷白替 beige（暖冷冲突修正）
    // textColor4/5 在 Naive UI 类型定义里被注释掉（见 node_modules/.../common/light.mjs），
    // 占位/禁用色用 placeholderColor / textColorDisabled 覆盖
    textColorBase: '#F0F6FC',      // 冷白主文字（GitHub Dark 同源，对比度 16:1）
    textColor1: '#F0F6FC',         // 标题/主文
    textColor2: '#C9D1D9',         // 正文/描述
    textColor3: '#8B949E',         // 次要/提示
    placeholderColor: '#6E7681',   // 占位（替 textColor4）
    textColorDisabled: '#484F58',  // 禁用（替 textColor5）
    // 暗色模式品牌色：baltic-blue 提亮
    primaryColor: '#1A659E',
    primaryColorHover: '#FF6B35',  // hover 切到警示橙（强对比）
    primaryColorPressed: '#004E89',
    primaryColorSuppl: '#004E89',
    successColor: '#10B981',
    successColorHover: '#34D399',
    successColorSuppl: '#059669',
    // 高警示 Warning：atomic-tangerine 暗色提亮
    warningColor: '#FF8559',
    warningColorHover: '#FFA785',
    warningColorSuppl: '#FF6B35',
    errorColor: '#F87171',
    errorColorHover: '#FCA5A5',
    errorColorSuppl: '#EF4444',
    // 副色：peach-glow 柔橙在暗色下变深一些
    infoColor: '#5BA3D4',
    infoColorSuppl: '#9AC0E0',
    borderColor: '#1A3A5C',
    dividerColor: '#0F2540',
    hoverColor: 'rgba(255, 107, 53, 0.12)',
    inputColorDisabled: '#0A1929',
    tableColorStriped: '#0A1929',

    // 质感：暗色模式统一圆角 + 橙色发光阴影
    borderRadius: '10px',
    borderRadiusSmall: '6px',
    boxShadow1: '0 1px 2px rgba(0, 0, 0, 0.4), 0 0 0 1px rgba(255, 107, 53, 0.08)',
    boxShadow2: '0 4px 12px rgba(0, 0, 0, 0.5), 0 0 24px rgba(255, 107, 53, 0.12)',
    boxShadow3: '0 8px 32px rgba(0, 0, 0, 0.6), 0 0 48px rgba(255, 107, 53, 0.18)',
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
  // 注入品牌色 Token 到 <head>
  if (!document.getElementById('brand-tokens')) {
    const style = document.createElement('style')
    style.id = 'brand-tokens'
    style.textContent = brandCss
    document.head.appendChild(style)
  }
})
</script>

<style>
html, body { margin: 0; padding: 0; font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei', sans-serif; }
h1, h2, h3, h4, h5, h6, .n-card-header__main, .n-statistic-value { font-family: 'Space Grotesk', 'PingFang SC', system-ui, sans-serif; font-weight: 600; }
code, pre, .mono, .n-code { font-family: 'JetBrains Mono', 'SF Mono', 'Fira Code', monospace; }

/* 页面背景：保持极浅中性色（重点是卡片各自颜色） */
.app-root {
  position: relative;
  min-height: 100vh;
  background: #F8FAFC;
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
  background: #0A1929 !important;
  border-right-color: #1A3A5C !important;
}
.is-dark .n-layout-header {
  background: #0A1929 !important;
  border-bottom-color: #1A3A5C !important;
}

/* ========== 质感与酷炫效果 ========== */

/* 全局：选中文字高亮用品牌色 */
::selection { background: rgba(30, 58, 138, 0.2); }
.is-dark ::selection { background: rgba(59, 130, 246, 0.3); }

/* 卡片：悬浮微提 + 阴影加深（详细样式见下方“液态玻璃”区块） */

/* 侧边栏品牌 Logo：品牌色渐变 + 盾牌光晕 */
.logo {
  position: relative;
  background: linear-gradient(135deg, #1E3A8A 0%, #2563EB 100%);
  color: #fff !important;
  border-bottom: 1px solid rgba(59, 130, 246, 0.3) !important;
  letter-spacing: 0.5px;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.2);
  overflow: hidden;
}
.logo::before {
  content: '';
  position: absolute;
  inset: 0;
  background: radial-gradient(circle at 30% 50%, rgba(255,255,255,0.15) 0%, transparent 60%);
  pointer-events: none;
}
.logo .n-icon {
  filter: drop-shadow(0 0 6px rgba(96, 165, 250, 0.6));
  animation: logo-pulse 3s ease-in-out infinite;
}
@keyframes logo-pulse {
  0%, 100% { filter: drop-shadow(0 0 6px rgba(96, 165, 250, 0.4)); }
  50%      { filter: drop-shadow(0 0 12px rgba(96, 165, 250, 0.9)); }
}

/* 菜单项文字基础色（覆盖 naive 默认变量，保证暗色下可读） */
.n-menu .n-menu-item-content,
.n-menu .n-menu-item-content-header,
.n-menu .n-menu-item-content__icon {
  color: #1F2937 !important;
}
.is-dark .n-menu .n-menu-item-content,
.is-dark .n-menu .n-menu-item-content-header,
.is-dark .n-menu .n-menu-item-content__icon {
  color: #F0F6FC !important;
}

/* 菜单选中/激活项：背景高亮 + 高对比文字 */
.n-menu-item-content--selected,
.n-menu-item-content--selected::before,
.n-menu-item-content--active,
.n-menu-item-content--active::before {
  background: rgba(88, 166, 255, 0.18) !important;
}
.n-menu-item-content--selected,
.n-menu-item-content--selected .n-menu-item-content-header,
.n-menu-item-content--selected .n-menu-item-content__icon,
.n-menu-item-content--active,
.n-menu-item-content--active .n-menu-item-content-header,
.n-menu-item-content--active .n-menu-item-content__icon {
  color: #004E89 !important;
}
.is-dark .n-menu-item-content--selected,
.is-dark .n-menu-item-content--selected::before,
.is-dark .n-menu-item-content--active,
.is-dark .n-menu-item-content--active::before {
  background: rgba(255, 107, 53, 0.28) !important;
}
.is-dark .n-menu-item-content--selected,
.is-dark .n-menu-item-content--selected .n-menu-item-content-header,
.is-dark .n-menu-item-content--selected .n-menu-item-content__icon,
.is-dark .n-menu-item-content--active,
.is-dark .n-menu-item-content--active .n-menu-item-content-header,
.is-dark .n-menu-item-content--active .n-menu-item-content__icon {
  color: #FFFFFF !important;
}

/* ============== 液态玻璃（Liquid Glass） ==============
   五个特征叠加才有“玻璃”质感：
   1. 大模糊 + saturate 调高（背景色彩更饱和）
   2. 边缘高光（顶部 1px 渐变白线 + 底部 1px 渐变暗线）
   3. 内部光晕（顶部一道白色淁变，模拟光线从上方照射）
   4. 半透背景（能透出下面内容的色块）
   5. 细微 grain 纹理（可选）
*/

/* 顶部 Header：轻量玻璃质感，暗色/亮色都保证 switch 清晰 */
.app-header {
  position: relative !important;
  height: 48px;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  padding: 0 20px;
  background: rgba(255, 255, 255, 0.78) !important;
  backdrop-filter: blur(16px) saturate(140%);
  -webkit-backdrop-filter: blur(16px) saturate(140%);
  border-bottom: 1px solid rgba(0, 78, 137, 0.08) !important;
  box-shadow: 0 1px 0 rgba(255, 255, 255, 0.5) inset,
              0 4px 12px rgba(30, 58, 138, 0.05);
}
.app-header::before {
  /* 顶部微弱高光线 */
  content: '';
  position: absolute;
  top: 0; left: 8%; right: 8%;
  height: 1px;
  background: linear-gradient(90deg, transparent 0%, rgba(255,255,255,0.6) 50%, transparent 100%);
  pointer-events: none;
}
.app-header::after {
  /* 极弱顶部光晕，避免强烈渐变 */
  content: '';
  position: absolute;
  top: 0; left: 0; right: 0;
  height: 40%;
  background: linear-gradient(180deg, rgba(255, 255, 255, 0.12) 0%, transparent 100%);
  pointer-events: none;
}
.is-dark .app-header {
  background: rgba(10, 25, 41, 0.88) !important;
  border-bottom: 1px solid rgba(91, 163, 212, 0.12) !important;
  box-shadow: 0 1px 0 rgba(91, 163, 212, 0.08) inset,
              0 4px 12px rgba(0, 0, 0, 0.3);
}
.is-dark .app-header::before {
  background: linear-gradient(90deg, transparent 0%, rgba(91, 163, 212, 0.25) 50%, transparent 100%);
}
.is-dark .app-header::after {
  background: linear-gradient(180deg, rgba(91, 163, 212, 0.04) 0%, transparent 100%);
}

/* 侧边栏：液态玻璃 */
.n-layout-sider {
  background: rgba(255, 255, 255, 0.35) !important;
  backdrop-filter: blur(20px) saturate(180%);
  -webkit-backdrop-filter: blur(20px) saturate(180%);
  box-shadow: 1px 0 0 rgba(255, 255, 255, 0.6) inset,
              -1px 0 0 rgba(0, 0, 0, 0.04) inset;
}
.is-dark .n-layout-sider {
  background: rgba(10, 25, 41, 0.55) !important;
  box-shadow: 1px 0 0 rgba(91, 163, 212, 0.18) inset,
              -1px 0 0 rgba(0, 0, 0, 0.4) inset;
}

/* 让彩色背景透过 layout 容器：layout 本身透明，只 glass 区域半透 */
.n-layout { background: transparent !important; }
.n-layout-content { background: transparent !important; }

/* 卡片：液态玻璃背景（用 ::before 造“光从上面照下来”效果） */
.n-card {
  position: relative;
  background: rgba(255, 255, 255, 0.55) !important;
  backdrop-filter: blur(16px) saturate(160%);
  -webkit-backdrop-filter: blur(16px) saturate(160%);
  border: 1px solid rgba(255, 255, 255, 0.4) !important;
  box-shadow: 0 1px 0 rgba(255, 255, 255, 0.7) inset,
              0 4px 16px rgba(30, 58, 138, 0.06),
              0 1px 3px rgba(30, 58, 138, 0.04) !important;
  transition: transform 0.3s cubic-bezier(0.4, 0, 0.2, 1),
              box-shadow 0.3s cubic-bezier(0.4, 0, 0.2, 1) !important;
}

/* 马卡龙调色板：顶部的 5 张卡片自动循环分配 5 种柔和彩色 */
.n-layout-content > .n-card:nth-child(5n+1) {
  background: linear-gradient(135deg, rgba(96, 165, 250, 0.25) 0%, rgba(255, 255, 255, 0.5) 100%) !important;
  border-color: rgba(96, 165, 250, 0.3) !important;
}
.n-layout-content > .n-card:nth-child(5n+2) {
  background: linear-gradient(135deg, rgba(168, 85, 247, 0.20) 0%, rgba(255, 255, 255, 0.5) 100%) !important;
  border-color: rgba(168, 85, 247, 0.25) !important;
}
.n-layout-content > .n-card:nth-child(5n+3) {
  background: linear-gradient(135deg, rgba(236, 72, 153, 0.20) 0%, rgba(255, 255, 255, 0.5) 100%) !important;
  border-color: rgba(236, 72, 153, 0.25) !important;
}
.n-layout-content > .n-card:nth-child(5n+4) {
  background: linear-gradient(135deg, rgba(34, 211, 238, 0.22) 0%, rgba(255, 255, 255, 0.5) 100%) !important;
  border-color: rgba(34, 211, 238, 0.3) !important;
}
.n-layout-content > .n-card:nth-child(5n+5) {
  background: linear-gradient(135deg, rgba(251, 191, 36, 0.22) 0%, rgba(255, 255, 255, 0.5) 100%) !important;
  border-color: rgba(251, 191, 36, 0.3) !important;
}

/* 暗色模式：取消马卡龙 5 色渐变背景（A 方案 · 2026-06-29 17:28 · maintainer拍板）
   原因：彩色透明渐变 + 深蓝底色叠加后，对比度被双重压低到 < 1.5:1（WCAG AA 要求 4.5:1）
   修复：所有卡片统一实色背景 + 品牌色边框，文字色独立于背景层（见上面 .is-dark .n-card 块）
   亮色模式马卡龙保留不动，maintainer说亮色 OK */
.is-dark .n-layout-content > .n-card {
  background: #0F2540 !important;
  border: 1px solid rgba(91, 163, 212, 0.20) !important;
}
.is-dark .n-layout-content > .n-card:nth-child(5n+1) {
  background: #0F2540 !important;  border-color: rgba(255, 107, 53, 0.30) !important;  /* 警告橙描边（A3 修正：与 tangerine / red 卡的渐变同色叠加问题 → 统一实色底，让卡片自己的渐变浮起来） */
}
.is-dark .n-layout-content > .n-card:nth-child(5n+2) {
  background: #0F2540 !important;  border-color: rgba(91, 163, 212, 0.35) !important;  /* 宝蓝描边 */
}
.is-dark .n-layout-content > .n-card:nth-child(5n+3) {
  background: #0F2540 !important;  border-color: rgba(91, 163, 212, 0.25) !important;
}
.is-dark .n-layout-content > .n-card:nth-child(5n+4) {
  background: #0F2540 !important;  border-color: rgba(91, 163, 212, 0.35) !important;
}
.is-dark .n-layout-content > .n-card:nth-child(5n+5) {
  background: #0F2540 !important;  border-color: rgba(91, 163, 212, 0.25) !important;
}
.n-card::before {
  /* 顶部光晕（从卡片上缘淁出） */
  content: '';
  position: absolute;
  top: 0; left: 0; right: 0;
  height: 60%;
  background: linear-gradient(180deg, rgba(255, 255, 255, 0.35) 0%, transparent 100%);
  border-radius: 10px 10px 0 0;
  pointer-events: none;
  z-index: 0;
}
.n-card > * { position: relative; z-index: 1; }
.n-card:hover {
  transform: translateY(-3px);
  box-shadow: 0 1px 0 rgba(255, 255, 255, 0.7) inset,
              0 12px 32px rgba(30, 58, 138, 0.12),
              0 4px 8px rgba(30, 58, 138, 0.06) !important;
}
.is-dark .n-card {
  background: rgba(15, 37, 64, 0.7) !important;
  border: 1px solid rgba(91, 163, 212, 0.18) !important;
  box-shadow: 0 1px 0 rgba(91, 163, 212, 0.2) inset,
              0 4px 16px rgba(0, 0, 0, 0.4),
              0 1px 3px rgba(0, 0, 0, 0.3) !important;
  color: #F0F6FC !important;  /* 冷白文字主色（beige 暖冷冲突，A 方案改为冷白） */
}
.is-dark .n-card::before {
  background: linear-gradient(180deg, rgba(91, 163, 212, 0.08) 0%, transparent 100%);
}
.is-dark .n-card:hover {
  box-shadow: 0 1px 0 rgba(91, 163, 212, 0.25) inset,
              0 12px 32px rgba(0, 0, 0, 0.6),
              0 4px 8px rgba(91, 163, 212, 0.2) !important;
}

/* 侧边栏 hover 项：渐变高光 */
.n-menu-item-content:hover {
  background: linear-gradient(90deg, rgba(30, 58, 138, 0.08) 0%, transparent 100%) !important;
}
.is-dark .n-menu-item-content:hover {
  background: linear-gradient(90deg, rgba(255, 107, 53, 0.18) 0%, transparent 100%) !important;
}

/* 表格行 hover：渐变高光 */
.n-data-table-tr:hover .n-data-table-td {
  background: linear-gradient(90deg, rgba(30, 58, 138, 0.04) 0%, transparent 100%) !important;
}
.is-dark .n-data-table-tr:hover .n-data-table-td {
  background: linear-gradient(90deg, rgba(255, 107, 53, 0.12) 0%, transparent 100%) !important;
}

/* 页面入场动画：卡片依次浮入 */
@keyframes fade-up {
  from { opacity: 0; transform: translateY(8px); }
  to   { opacity: 1; transform: translateY(0); }
}
.n-layout-content > * {
  animation: fade-up 0.4s cubic-bezier(0.4, 0, 0.2, 1) backwards;
}
.n-layout-content > *:nth-child(1) { animation-delay: 0.05s; }
.n-layout-content > *:nth-child(2) { animation-delay: 0.10s; }
.n-layout-content > *:nth-child(3) { animation-delay: 0.15s; }
.n-layout-content > *:nth-child(4) { animation-delay: 0.20s; }
.n-layout-content > *:nth-child(5) { animation-delay: 0.25s; }

/* 主按钮：品牌渐变 */
.n-button:not(.n-button--default-type):not(.n-button--tertiary-type):not(.n-button--quaternary-type):not(.n-button--text-type) {
  background: linear-gradient(135deg, #004E89 0%, #1A659E 100%) !important;
  border: none !important;
  box-shadow: 0 2px 8px rgba(0, 78, 137, 0.35);
  transition: all 0.2s ease !important;
  color: #FFFFFF !important;
}
.n-button:not(.n-button--default-type):hover:not(.n-button--disabled) {
  box-shadow: 0 4px 16px rgba(0, 78, 137, 0.5) !important;
  transform: translateY(-1px);
}

/* 禁用按钮：亮色 / 暗色都明确文字色（不靠透明度叠加） */
.n-button.n-button--disabled,
.n-button[disabled] {
  opacity: 1 !important;  /* 覆盖 Naive UI 默认的 0.5 透明 */
  background: rgba(100, 116, 139, 0.4) !important;
  color: #6B7280 !important;
  cursor: not-allowed !important;
  box-shadow: none !important;
}
.is-dark .n-button.n-button--disabled,
.is-dark .n-button[disabled] {
  background: rgba(91, 163, 212, 0.15) !important;
  color: #B8C5D5 !important;  /* 暗色下 disabled 文字提亮，能看清 */
}

/* secondary / tertiary 按钮 disabled 文字色 */
.is-dark .n-button.n-button--default-type.n-button--disabled,
.is-dark .n-button.n-button--tertiary-type.n-button--disabled,
.is-dark .n-button.n-button--quaternary-type.n-button--disabled {
  color: #94A3B8 !important;
  opacity: 1 !important;
}

/* 统计数值：品牌色 + 轻微发光 */
.n-statistic-value {
  background: linear-gradient(135deg, #1E3A8A 0%, #2563EB 100%);
  -webkit-background-clip: text;
  background-clip: text;
  -webkit-text-fill-color: transparent;
  font-weight: 700 !important;
}
.is-dark .n-statistic-value {
  background: linear-gradient(135deg, #FF8559 0%, #F7C59F 100%);
  -webkit-background-clip: text;
  background-clip: text;
  -webkit-text-fill-color: transparent;
}

/* 标签页 active 下划线：品牌渐变 */
.n-tabs .n-tabs-rail .n-tabs-tab--active .n-tabs-tab__underline {
  background: linear-gradient(90deg, #1E3A8A 0%, #2563EB 100%) !important;
  height: 3px !important;
  box-shadow: 0 0 8px rgba(59, 130, 246, 0.5);
}

/* 滚动条：品牌色细条 */
::-webkit-scrollbar { width: 8px; height: 8px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb {
  background: linear-gradient(180deg, #94A3B8 0%, #475569 100%);
  border-radius: 4px;
}
::-webkit-scrollbar-thumb:hover {
  background: linear-gradient(180deg, #2563EB 0%, #1E3A8A 100%);
}
</style>
