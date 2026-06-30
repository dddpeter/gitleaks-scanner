<template>
  <n-data-table :single-line="false"
    :columns="columns"
    :data="projects"
    :row-key="(row: Project) => row.id"
    :loading="loading"
    size="small"
    :max-height="maxHeight"
    virtual-scroll
    :pagination="pagination"
  />
</template>

<script setup lang="ts">
import { h, inject, computed, type Ref } from 'vue'
import { NDataTable, NTag, NSwitch, NButton, NSpace, NPopconfirm } from 'naive-ui'
import type { PaginationProps } from 'naive-ui'

const darkMode = inject<Ref<boolean>>('darkMode', { value: false } as any)
const linkColor = computed(() => darkMode.value ? '#58A6FF' : '#4098fc')

export interface Project {
  id: number
  sys_name: string
  sv_name: string
  git_url: string
  is_enabled: number
}

const props = withDefaults(defineProps<{
  projects: Project[]
  loading?: boolean
  maxHeight?: number | string
  showActions?: boolean
  pagination?: false | PaginationProps
}>(), {
  loading: false,
  maxHeight: 500,
  showActions: true,
  pagination: false,
})

const emit = defineEmits<{
  (e: 'toggle', id: number, enabled: number): void
  (e: 'delete', id: number): void
}>()

const columns = [
  {
    title: 'ID',
    key: 'id',
    width: 60,
    align: 'right' as const,
  },
  {
    title: '系统名',
    key: 'sys_name',
    width: 150,
    ellipsis: { tooltip: true },
  },
  {
    title: '服务名',
    key: 'sv_name',
    width: 200,
    ellipsis: { tooltip: true },
  },
  {
    title: 'Git URL',
    key: 'git_url',
    ellipsis: { tooltip: true },
    render: (row: Project) => h('a', {
      href: row.git_url,
      target: '_blank',
      rel: 'noopener noreferrer',
      style: `color: ${linkColor.value}; text-decoration: none`,
    }, row.git_url),
  },
  {
    title: '启用',
    key: 'is_enabled',
    width: 80,
    align: 'center' as const,
    render: (row: Project) => h(NSwitch, {
      value: row.is_enabled === 1,
      onUpdateValue: (val: boolean) => emit('toggle', row.id, val ? 1 : 0),
    }),
  },
  {
    title: '状态',
    key: 'is_enabled',
    width: 60,
    align: 'center' as const,
    render: (row: Project) => h(NTag, {
      type: row.is_enabled === 1 ? 'success' : 'default',
      size: 'small',
    }, () => row.is_enabled === 1 ? '启用' : '停用'),
  },
]

if (props.showActions) {
  columns.push({
    title: '操作',
    key: 'actions',
    width: 80,
    align: 'center' as const,
    render: (row: Project) => h(NSpace, { justify: 'center' }, () => [
      h(NPopconfirm, {
        onPositiveClick: () => emit('delete', row.id),
      }, {
        trigger: () => h(NButton, { size: 'small', type: 'error', quaternary: true }, () => '删除'),
        default: () => '确认删除？',
      }),
    ]),
  })
}
</script>
