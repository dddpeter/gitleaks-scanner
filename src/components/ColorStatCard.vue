<script setup lang="ts">
/**
 * ColorStatCard - 彩色液态玻璃统计卡
 * 左右结构：图标左 + 数字/标签右，渐变背景，高饱和，质感足
 *
 * 用法：
 *   <ColorStatCard color="tangerine" :icon="FolderOutline" label="项目数" :value="42" />
 */
import { inject } from 'vue'
import { NIcon } from 'naive-ui'

interface Props {
  color?: 'tangerine' | 'azure' | 'peach' | 'baltic' | 'amber' | 'green' | 'red' | 'slate'
  icon?: any
  label: string
  value: string | number
  loading?: boolean
}

const props = withDefaults(defineProps<Props>(), {
  loading: false,
})

// 暗色模式状态（App.vue 通过 provide('darkMode', ref) 注入）
// 注意：inject 拿到的是 Ref<boolean>，模板里直接用 darkMode（自动解包），不要写 darkMode.value（A3 修正 2026-06-29 17:32）
const darkMode = inject<import('vue').Ref<boolean> | undefined>('darkMode', undefined)
</script>

<template>
  <div class="color-stat" :class="[`c-${color}`, { 'is-dark': darkMode, loading }]">
    <!-- 顶部光晕 -->
    <div class="glow-top" />
    <!-- 左下光晕 -->
    <div class="glow-corner" />

    <!-- 左右结构 -->
    <div class="row">
      <div class="icon-box">
        <n-icon v-if="icon" :size="28">
          <component :is="icon" />
        </n-icon>
      </div>
      <div class="text">
        <div class="value">{{ value }}</div>
        <div class="label">{{ label }}</div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.color-stat {
  position: relative;
  border-radius: 14px;
  padding: 18px 22px;
  min-height: 96px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.5);
  /* A4 修正（2026-06-29 17:39）：加 opaque 底层，避免 8 个 is-dark 渐变高透明卡在页底 #0A0E14 上变“半透明 ”
     亮色态不设底层（保留亮色渐变）；暗色态加 #0F2540 底层保证色彩饱和与文字对比度 */
  backdrop-filter: blur(24px) saturate(200%);
  -webkit-backdrop-filter: blur(24px) saturate(200%);
  box-shadow:
    0 1px 0 rgba(255, 255, 255, 0.8) inset,
    0 -1px 0 rgba(0, 0, 0, 0.05) inset,
    0 6px 20px rgba(0, 78, 137, 0.12),
    0 2px 6px rgba(0, 0, 0, 0.04);
  transition:
    transform 0.3s cubic-bezier(0.4, 0, 0.2, 1),
    box-shadow 0.3s cubic-bezier(0.4, 0, 0.2, 1);
  cursor: default;
}
.color-stat:hover {
  transform: translateY(-4px);
  box-shadow:
    0 1px 0 rgba(255, 255, 255, 0.9) inset,
    0 -1px 0 rgba(0, 0, 0, 0.05) inset,
    0 16px 40px rgba(0, 78, 137, 0.2),
    0 6px 12px rgba(0, 78, 137, 0.1);
}

/* A4：暗色态 opaque 底层（深蓝）—— 挡页面 #0A0E14 透过来，保色彩饱和和文字对比度
   使用 background-image + background-color 拆分，避开下面 8 个 is-dark 块中 background: linear-gradient(...) shorthand 覆盖 background-color 的问题 */
.color-stat.is-dark {
  background-color: #0F2540;
  background-image: none;  /* 清空 8 个 is-dark 块渐变，改用子元素包背景 */
}

/* 顶部光晕：玻璃上缘反光 */
.glow-top {
  position: absolute;
  top: 0; left: 0; right: 0;
  height: 50%;
  background: linear-gradient(180deg, rgba(255, 255, 255, 0.45) 0%, transparent 100%);
  pointer-events: none;
  z-index: 0;
}

/* 左下光晕：彩色光斑 */
.glow-corner {
  position: absolute;
  left: -40px;
  bottom: -40px;
  width: 120px;
  height: 120px;
  border-radius: 50%;
  background: radial-gradient(circle, var(--c-glow) 0%, transparent 70%);
  pointer-events: none;
  filter: blur(20px);
  opacity: 0.6;
  z-index: 0;
}

.row {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 16px;
}

/* 图标盒：大而有存在感（28px icon + 54px 容器） */
.icon-box {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 54px;
  height: 54px;
  border-radius: 14px;
  background: var(--c-icon-bg);
  color: #fff;
  box-shadow:
    0 4px 12px var(--c-icon-shadow),
    0 1px 0 rgba(255, 255, 255, 0.4) inset;
}

.text {
  flex: 1;
  min-width: 0;
}

/* 数字：更稳重更扎实 */
.value {
  font-size: 30px;
  font-weight: 800;
  font-family: 'Space Grotesk', sans-serif;
  line-height: 1.05;
  color: var(--c-text);
  letter-spacing: -1px;
  margin-bottom: 4px;
}

/* 标签：更精细 */
.label {
  font-size: 12px;
  font-weight: 600;
  color: var(--c-text-2);
  letter-spacing: 0.5px;
  text-transform: uppercase;
}

/* ============ 8 种渐变配色 ============ */

/* 1. Tangerine - Atomic Tangerine 警示橙（高警示） */
.color-stat.c-tangerine {
  background: linear-gradient(135deg,
    rgba(255, 107, 53, 0.55) 0%,
    rgba(247, 197, 159, 0.45) 100%);
  border-color: rgba(255, 107, 53, 0.5);
  --c-text: #7A2A00;
  --c-text-2: #A33A0E;
  --c-icon-bg: linear-gradient(135deg, #FF6B35 0%, #E55A24 100%);
  --c-icon-shadow: rgba(255, 107, 53, 0.5);
  --c-glow: rgba(255, 107, 53, 0.7);
}
.color-stat.c-tangerine.is-dark {
  background-image: linear-gradient(135deg,
    rgba(255, 107, 53, 0.55) 0%,
    rgba(247, 197, 159, 0.35) 100%);
  /* A4 撒回（A3 17:32）：统一冷白文字，依赖 .color-stat opaque 底层（#0F2540）保证对比度 */
  --c-text: #FFFFFF;
  --c-text-2: #FFD0B0;
}

/* 2. Azure - Steel Azure 品牌主色 */
.color-stat.c-azure {
  background: linear-gradient(135deg,
    rgba(0, 78, 137, 0.45) 0%,
    rgba(26, 101, 158, 0.50) 100%);
  border-color: rgba(0, 78, 137, 0.45);
  --c-text: #002A4D;
  --c-text-2: #003E6B;
  --c-icon-bg: linear-gradient(135deg, #004E89 0%, #003A6A 100%);
  --c-icon-shadow: rgba(0, 78, 137, 0.5);
  --c-glow: rgba(0, 78, 137, 0.6);
}
.color-stat.c-azure.is-dark {
  background-image: linear-gradient(135deg,
    rgba(26, 101, 158, 0.65) 0%,
    rgba(91, 163, 212, 0.40) 100%);
  --c-text: #FFFFFF;
  --c-text-2: #C5DCEF;
}

/* 3. Peach - Peach Glow 柔橙 */
.color-stat.c-peach {
  background: linear-gradient(135deg,
    rgba(247, 197, 159, 0.65) 0%,
    rgba(255, 107, 53, 0.30) 100%);
  border-color: rgba(247, 197, 159, 0.6);
  --c-text: #7A4A1F;
  --c-text-2: #A66A30;
  --c-icon-bg: linear-gradient(135deg, #F7C59F 0%, #E8A874 100%);
  --c-icon-shadow: rgba(247, 197, 159, 0.6);
  --c-glow: rgba(247, 197, 159, 0.7);
}
.color-stat.c-peach.is-dark {
  background-image: linear-gradient(135deg,
    rgba(247, 197, 159, 0.55) 0%,
    rgba(255, 107, 53, 0.30) 100%);
  /* A4 撒回 */
  --c-text: #FFFFFF;
  --c-text-2: #FFE5C8;
}

/* 4. Baltic - Baltic Blue 副主色 */
.color-stat.c-baltic {
  background: linear-gradient(135deg,
    rgba(26, 101, 158, 0.45) 0%,
    rgba(0, 78, 137, 0.50) 100%);
  border-color: rgba(26, 101, 158, 0.45);
  --c-text: #0E3A5C;
  --c-text-2: #1A659E;
  --c-icon-bg: linear-gradient(135deg, #1A659E 0%, #004E89 100%);
  --c-icon-shadow: rgba(26, 101, 158, 0.5);
  --c-glow: rgba(26, 101, 158, 0.6);
}
.color-stat.c-baltic.is-dark {
  background-image: linear-gradient(135deg,
    rgba(26, 101, 158, 0.65) 0%,
    rgba(91, 163, 212, 0.40) 100%);
  --c-text: #FFFFFF;
  --c-text-2: #C5DCEF;
}

/* 5. Amber - 暖色辅助 */
.color-stat.c-amber {
  background: linear-gradient(135deg,
    rgba(255, 133, 89, 0.50) 0%,
    rgba(247, 197, 159, 0.50) 100%);
  border-color: rgba(255, 133, 89, 0.45);
  --c-text: #7A3500;
  --c-text-2: #B04500;
  --c-icon-bg: linear-gradient(135deg, #FF8559 0%, #FF6B35 100%);
  --c-icon-shadow: rgba(255, 133, 89, 0.5);
  --c-glow: rgba(255, 133, 89, 0.6);
}
.color-stat.c-amber.is-dark {
  background-image: linear-gradient(135deg,
    rgba(255, 133, 89, 0.55) 0%,
    rgba(247, 197, 159, 0.35) 100%);
  /* A4 撒回 */
  --c-text: #FFFFFF;
  --c-text-2: #FFD0B0;
}

/* 6. Green - 通过/成功 */
.color-stat.c-green {
  background: linear-gradient(135deg,
    rgba(16, 185, 129, 0.45) 0%,
    rgba(52, 211, 153, 0.40) 100%);
  border-color: rgba(16, 185, 129, 0.45);
  --c-text: #064E3B;
  --c-text-2: #047857;
  --c-icon-bg: linear-gradient(135deg, #10B981 0%, #059669 100%);
  --c-icon-shadow: rgba(16, 185, 129, 0.5);
  --c-glow: rgba(16, 185, 129, 0.6);
}
.color-stat.c-green.is-dark {
  background-image: linear-gradient(135deg,
    rgba(16, 185, 129, 0.55) 0%,
    rgba(52, 211, 153, 0.35) 100%);
  --c-text: #FFFFFF;
  --c-text-2: #C0F4D8;
}

/* 7. Red - 错误/严重 */
.color-stat.c-red {
  background: linear-gradient(135deg,
    rgba(220, 38, 38, 0.50) 0%,
    rgba(248, 113, 113, 0.40) 100%);
  border-color: rgba(220, 38, 38, 0.5);
  --c-text: #7F1D1D;
  --c-text-2: #991B1B;
  --c-icon-bg: linear-gradient(135deg, #DC2626 0%, #B91C1C 100%);
  --c-icon-shadow: rgba(220, 38, 38, 0.5);
  --c-glow: rgba(220, 38, 38, 0.6);
}
.color-stat.c-red.is-dark {
  background-image: linear-gradient(135deg,
    rgba(220, 38, 38, 0.60) 0%,
    rgba(248, 113, 113, 0.35) 100%);
  --c-text: #FFFFFF;
  --c-text-2: #FECACA;
}

/* 8. Slate - Beige 中性 */
.color-stat.c-slate {
  background: linear-gradient(135deg,
    rgba(239, 239, 208, 0.70) 0%,
    rgba(247, 197, 159, 0.40) 100%);
  border-color: rgba(100, 116, 139, 0.3);
  --c-text: #334155;
  --c-text-2: #64748B;
  --c-icon-bg: linear-gradient(135deg, #475569 0%, #334155 100%);
  --c-icon-shadow: rgba(71, 85, 105, 0.4);
  --c-glow: rgba(100, 116, 139, 0.5);
}
.color-stat.c-slate.is-dark {
  background-image: linear-gradient(135deg,
    rgba(100, 116, 139, 0.55) 0%,
    rgba(148, 163, 184, 0.30) 100%);
  --c-text: #FFFFFF;
  --c-text-2: #DCE3EC;
}
</style>
