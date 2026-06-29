<script setup lang="ts">
/**
 * MessageBridge - 把 Naive UI 的 message/dialog/notification 实例挂到 window 上
 * 供老代码 window.$message?.xxx() 使用。
 *
 * 关键：useMessage() 必须在 <n-message-provider> 子组件的 setup 里调用，
 * 此组件的渲染位置嵌在 App.vue 三层 provider 内部，因此能正确 inject。
 */
import { useMessage, useDialog, useNotification } from 'naive-ui'

;(window as any).$message = useMessage()
;(window as any).$dialog = useDialog()
;(window as any).$notification = useNotification()
</script>

<template>
  <slot />
</template>
