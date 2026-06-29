import { createApp } from 'vue'
import { createPinia } from 'pinia'
import router from './router'
import App from './App.vue'

// NaiveUI global setup
import { createDiscreteApi } from 'naive-ui'

const { message, dialog, notification } = createDiscreteApi(
  ['message', 'dialog', 'notification'],
  {
    configProviderProps: {
      locale: undefined,
    },
  }
)

// Inject into window for use in components via window.$message
const app = createApp(App)
app.provide('message', message)
app.provide('dialog', dialog)
app.provide('notification', notification)
app.config.globalProperties.$message = message
app.config.globalProperties.$dialog = dialog
app.config.globalProperties.$notification = notification

// Mount vue plugins
app.use(createPinia())
app.use(router)
app.mount('#app')
