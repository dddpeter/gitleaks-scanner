/**
 * Severity 色板（A + C 方案）
 *
 * A 方案：解决 warning vs error 撞色相
 *   - warning 从 tangerine #FF6B35 改 amber #F59E0B，色相从 16° 推到 38°
 *   - error 保持 red-600 #DC2626，色相 0°
 *   - 红(0°) vs 琥珀(38°)：色相差 38°，AA 对比清晰
 *
 * C 方案：severity 和 status 视觉分得开
 *   - 5 段色相梯度：red(0°) → amber(38°) → lime(80°) → sky(200°)
 *   - LOW 之前是灰色无专属色，改为 lime 绿补全 4 段
 *   - 亮暗双模式独立调色（暗色提亮一档 +20% lightness）
 *
 * 配套：Findings.vue 的 statusType 复用同一套，severity 走这个文件、status 单独定义
 */

export type SeverityLevel = 'CRITICAL' | 'HIGH' | 'MEDIUM' | 'LOW' | 'INFO'

export interface SeverityColor {
  /** 背景色（亮模式） */
  bg: string
  /** 文字色（亮模式） */
  text: string
  /** 背景色（暗模式） */
  bgDark: string
  /** 文字色（暗模式） */
  textDark: string
  /** 图表用的纯色（亮） */
  chart: string
  /** 图表用的纯色（暗） */
  chartDark: string
}

export const SEVERITY_COLORS: Record<SeverityLevel, SeverityColor> = {
  CRITICAL: {
    bg: '#FEE2E2',       // red-100
    text: '#7F1D1D',     // red-900（深红文字，亮底深字 12.5:1）
    bgDark: '#450A0A',   // red-950
    textDark: '#FECACA', // red-200
    chart: '#B91C1C',    // red-700
    chartDark: '#EF4444',// red-500
  },
  HIGH: {
    bg: '#FECACA',       // red-200
    text: '#7F1D1D',     // red-900
    bgDark: '#7F1D1D',   // red-900
    textDark: '#FECACA', // red-200
    chart: '#DC2626',    // red-600
    chartDark: '#F87171',// red-400
  },
  MEDIUM: {
    bg: '#FEF3C7',       // amber-100
    text: '#78350F',     // amber-900
    bgDark: '#451A03',   // amber-950
    textDark: '#FDE68A', // amber-200
    chart: '#F59E0B',    // amber-500
    chartDark: '#FBBF24',// amber-400
  },
  LOW: {
    bg: '#ECFCCB',       // lime-100
    text: '#365314',     // lime-900
    bgDark: '#1A2E05',   // lime-950
    textDark: '#D9F99D', // lime-200
    chart: '#65A30D',    // lime-600
    chartDark: '#A3E635',// lime-400
  },
  INFO: {
    bg: '#E0F2FE',       // sky-100
    text: '#0C4A6E',     // sky-900
    bgDark: '#082F49',   // sky-950
    textDark: '#BAE6FD', // sky-200
    chart: '#0284C7',    // sky-600
    chartDark: '#38BDF8',// sky-400
  },
}

export const SEVERITY_ORDER: SeverityLevel[] = ['CRITICAL', 'HIGH', 'MEDIUM', 'LOW', 'INFO']

/** 兼容旧 severity（lowercase） */
export function normalizeSeverity(s: string): SeverityLevel {
  const u = s.toUpperCase()
  if (u === 'CRITICAL' || u === 'HIGH' || u === 'MEDIUM' || u === 'LOW' || u === 'INFO') {
    return u
  }
  return 'INFO'  // fallback
}

// ============================================================
// Trend 业务状态色板（与 severity 区分色相，2026-06-30）
// ============================================================
// severity 5 段用色：red(0°)/amber(38°)/lime(80°)/sky(200°)
// trend 4 条线用色（避开以上色相）：
//   - 已泄露 red-600    0°（和 HIGH 同色相但不同维度，pie + line 场景不冲突）
//   - 未解决 purple-600  270°（完全不和 severity 撞）
//   - 已解决 emerald-500 160°（和 severity LOW lime 80° 拉开 80°）
//   - 误报 gray-500      220°（不参与色相对比，语义中性）
export type TrendSeries = 'leaked' | 'unresolved' | 'resolved' | 'fp'

export interface TrendColor {
  light: string
  dark: string
}

export const TREND_COLORS: Record<TrendSeries, TrendColor> = {
  leaked:     { light: '#DC2626', dark: '#F87171' },  // red-600 / red-400
  unresolved: { light: '#9333EA', dark: '#C084FC' },  // purple-600 / purple-400
  resolved:   { light: '#10B981', dark: '#34D399' },  // emerald-500 / emerald-400
  fp:         { light: '#6B7280', dark: '#8B949E' },  // gray-500 / GitHub dark gray
}

// ============================================================
// ScanProgress 进度条状态色（跟随 n-progress status）
// ============================================================
// status: default / success / error / warning / info
// 不在这里重复定义，n-progress 默认会从主题读 successColor / errorColor
// 这里仅在需要“重写”时使用，比如扫描进行中希望是 primary 蓝
export const SCAN_PROGRESS_ACTIVE = {
  light: '#004E89',  // steel-azure
  dark: '#1A659E',   // baltic-blue
}
