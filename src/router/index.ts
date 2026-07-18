import { createRouter, createWebHashHistory } from 'vue-router'

const routes = [
  { path: '/', redirect: '/dashboard' },
  { path: '/dashboard', name: 'Dashboard', component: () => import('../views/Dashboard.vue'), meta: { title: '仪表盘', icon: 'grid' } },
  { path: '/projects', name: 'Projects', component: () => import('../views/Projects.vue'), meta: { title: '项目管理', icon: 'folder' } },
  { path: '/scan', name: 'Scan', component: () => import('../views/Scan.vue'), meta: { title: '扫描管理', icon: 'search' } },
  { path: '/findings', name: 'Findings', component: () => import('../views/Findings.vue'), meta: { title: '泄露发现', icon: 'alert' } },
  { path: '/false-positives', name: 'FalsePositives', component: () => import('../views/FalsePositives.vue'), meta: { title: '误报管理', icon: 'filter' } },
  { path: '/team', name: 'Team', component: () => import('../views/Team.vue'), meta: { title: '团队管理', icon: 'people' } },
  { path: '/history', name: 'History', component: () => import('../views/History.vue'), meta: { title: '历史对比', icon: 'time' } },
  { path: '/reports', name: 'Reports', component: () => import('../views/Reports.vue'), meta: { title: '报告导出', icon: 'document' } },
  { path: '/settings', name: 'Settings', component: () => import('../views/Settings.vue'), meta: { title: '设置', icon: 'settings' } },
]

export default createRouter({
  history: createWebHashHistory(),
  routes,
})
