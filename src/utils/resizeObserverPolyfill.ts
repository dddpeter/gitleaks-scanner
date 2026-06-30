/**
 * ResizeObserver loop 警告兜底
 *
 * 现象：Naive UI 的 n-data-table / n-card / n-layout 在路由切换、菜单点击
 *      等场景下会触发 "ResizeObserver loop completed with undelivered
 *      notifications" 警告。本质是 ResizeObserver 回调里同步触发了新的
 *      尺寸变化，浏览器检测到 layout thrash。
 *
 * 根治思路（参考 WICG 官方推荐）：
 *   把回调包到 requestAnimationFrame 里，让浏览器把"通知 - 重新计算布局"
 *   分散到不同帧，避免同帧内的死循环。
 *
 * 必须在应用最早阶段（main.ts 顶部）import 一次，让 polyfill 覆盖原生的
 * ResizeObserver，所有 Naive UI 组件就能自动受益，不需要每个组件单独改。
 */

if (typeof window !== 'undefined' && typeof window.ResizeObserver !== 'undefined') {
  const OriginalResizeObserver = window.ResizeObserver

  // 已经被 polyfill 过就不再重复（防止 HMR 时叠加）
  if (!(OriginalResizeObserver as any).__isRoPolyfilled) {
    class SafeResizeObserver implements ResizeObserver {
      private observer: ResizeObserver
      private rafIds = new Set<number>()

      constructor(callback: ResizeObserverCallback) {
        // 把所有 entries 在下一帧统一派发，避免同帧内 cascade
        this.observer = new OriginalResizeObserver((entries, obs) => {
          const rafId = requestAnimationFrame(() => {
            this.rafIds.delete(rafId)
            try {
              callback(entries, obs)
            } catch (e) {
              // 不让单次回调错误破坏后续 ResizeObserver
              console.error('[SafeResizeObserver] callback error:', e)
            }
          })
          this.rafIds.add(rafId)
        })
      }

      observe(target: Element, options?: ResizeObserverOptions) {
        this.observer.observe(target, options)
      }

      unobserve(target: Element) {
        this.observer.unobserve(target)
      }

      disconnect() {
        this.rafIds.forEach(id => cancelAnimationFrame(id))
        this.rafIds.clear()
        this.observer.disconnect()
      }

      // 标记一下，便于 HMR / 测试识别
      readonly __isRoPolyfilled = true as const
    }

    ;(SafeResizeObserver as any).__isRoPolyfilled = true
    window.ResizeObserver = SafeResizeObserver as unknown as typeof ResizeObserver
  }
}

export {}
