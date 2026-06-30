// 必须在 createApp 之前 import，让 ResizeObserver polyfill 覆盖 Naive UI 之前生效
// 解决 "ResizeObserver loop completed with undelivered notifications" 警告
import './utils/resizeObserverPolyfill'
import { createApp } from 'vue'
import { createPinia } from 'pinia'
import router from './router'
import App from './App.vue'

// Mount vue plugins
const app = createApp(App)
app.use(createPinia())
app.use(router)
app.mount('#app')

// 注：原来在 main.ts 里用 createDiscreteApi 创建了独立的 message/dialog/notification 实例，
// 但 App.vue 顶层已经包裹了 n-message-provider / n-dialog-provider / n-notification-provider。
// 两套 provider 并存会导致 createDiscreteApi 的 teleport 容器在路由切换时与 Vue flushJobs
// 撞车（`null is not an object (evaluating 'node.parentNode')`）。
// 修法：只用 App.vue 里的 provider，组件改用 useMessage()/useDialog()/useNotification()，
// 或者通过 window.$message 等全局属性（由 App.vue 内部注入）。

