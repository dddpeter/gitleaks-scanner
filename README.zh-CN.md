<div align="center">

<img src="./src-tauri/icons/icon.png" alt="Gitleaks Scanner Logo" width="160">

# Gitleaks Scanner

[English](./README.md) | 简体中文

基于 [gitleaks](https://github.com/gitleaks/gitleaks) 的跨平台桌面 GUI——批量扫描 Git 仓库中的泄露密钥、分诊发现、按团队分配并导出报告。使用 Tauri 2（Rust）+ Vue 3 构建。

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.10-blue.svg)](https://tauri.app)
[![Vue](https://img.shields.io/badge/Vue-3.5-42b883.svg)](https://vuejs.org)

</div>

## ✨ 功能特性

- **项目管理** —— 通过 CSV 或外部 SQLite 数据库批量导入项目，切换启用状态，按团队分组。
- **扫描调度** —— 支持全量历史（`git`）与快速（`--no-git`）两种模式，可配置并发数，实时进度，失败批次重试。
- **发现分诊** —— 按严重度 / 项目 / 规则 / 状态筛选，批量标记误报或确认，逐团队分配。
- **误报规则** —— 基于正则的误报抑制，保存前可测试，可对历史发现重新应用。
- **AI 预分析** —— 可选的 OpenAI 兼容大模型端点，用于标记疑似误报并建议分配人。
- **仪表盘与趋势** —— 严重度分布、项目分布、随时间变化的泄露趋势。
- **历史对比** —— 当前批次与历史扫描差异对比，钻取查看新增 / 已解决的发现。
- **报告导出** —— HTML（密钥已脱敏）与 CSV 导出，以及按团队拆分的 xlsx 分配表。
- **密钥脱敏** —— 所有渲染的报告（HTML 与 CSV）均对密钥脱敏，避免二次泄露。

> 💡 当前界面为简体中文（zh-CN）。国际化（i18n）已在路线图中——参见 [贡献指南](./CONTRIBUTING.zh-CN.md)。

## 📸 界面截图

<!-- TODO: 将 Dashboard / Findings / Scan / Settings 的截图放入 docs/screenshots/ -->

## 🛠️ 技术栈

| 层 | 技术 |
|----|------|
| 外壳 | [Tauri 2](https://tauri.app)（Rust） |
| 后端 | Rust、tokio、rusqlite（内嵌 SQLite）、reqwest、rust_xlsxwriter |
| 前端 | Vue 3.5 + TypeScript、Vite、Naive UI、Pinia、vue-router、ECharts |
| 扫描器 | [gitleaks](https://github.com/gitleaks/gitleaks)（外部二进制） |

## ✅ 环境要求

- **Rust** ≥ 1.77.2（含 `cargo`）—— https://rustup.rs
- **Node.js** ≥ 18（含 `npm`）
- **[gitleaks](https://github.com/gitleaks/gitleaks)** 已安装并位于 `PATH` 中（或在设置中指定路径）
- **Tauri 系统依赖** —— 参见 [Tauri 前置依赖指南](https://v2.tauri.app/start/prerequisites/)（如 Linux 需要 `webkit2gtk` + `libayatana-appindicator`）

## 🚀 快速开始（开发模式）

```bash
# 1. 安装前端依赖
npm install

# 2. 以开发模式运行桌面应用（同时启动 Tauri 与 Vite）
npm run tauri dev
```

应用的所有数据存放在 `~/.gitleaks-scanner/`：

```
~/.gitleaks-scanner/
├── scanner_app.db   # SQLite 数据库（项目、发现、设置等）
├── .env             # GitLab 凭据（GITLAB_USER / GITLAB_TOKEN）
├── workspace/       # 用于 --no-git 扫描的克隆仓库
└── reports/         # 生成的 HTML / CSV / xlsx 报告
```

### 配置

1. 打开应用 → **设置**。
2. 配置路径：扫描工作区、报告输出目录、gitleaks 二进制、sonar-scanner（可选）、并发数、默认扫描模式。
3. 在 **环境变量** 下设置 `GITLAB_USER` 和 `GITLAB_TOKEN`，以便应用能克隆私有仓库（用于 `--no-git` 扫描）。这些会写入 `~/.gitleaks-scanner/.env`。
4. *（可选）* 在 **AI** 下配置 OpenAI 兼容端点，启用误报预测与分配人建议。

环境变量模板见 [`.env.example`](./.env.example)。

### 示例数据（可选）

想不配置 GitLab 或不运行真实扫描就体验界面？应用内置了一组精选示例数据（8 个项目、2 个扫描批次、约 30 条覆盖各种严重度、误报、AI 预测与团队分配的发现）。

**方式 A —— 一键加载（推荐）：** 启动应用，进入 **设置**，点击 **"加载示例数据"**。仅对空数据库生效，绝不覆盖真实数据。

**方式 B —— SQL 导入（适用于无界面环境）：**

```bash
sqlite3 ~/.gitleaks-scanner/scanner_app.db < docs/sample_data.sql
```

任选其一后，仪表盘、发现、历史对比、误报管理、报告等页面都会有数据展示。如需重置，删除 `~/.gitleaks-scanner/scanner_app.db` 后重启应用即可。

## 📦 构建发布包

```bash
npm run tauri build
```

这会为当前操作系统生成原生安装包（Windows 的 `.msi`/`.exe`、macOS 的 `.dmg`/`.app`、Linux 的 `.deb`/`.AppImage`），输出在 `src-tauri/target/release/bundle/`。

## 🧪 开发脚本

```bash
npm run dev          # Vite 开发服务器（仅前端）
npm run build        # 类型检查（vue-tsc）+ 前端生产构建
npm run tauri dev    # 完整桌面应用开发模式
npm run tauri build  # 构建原生发布包
```

Rust 侧（在 `src-tauri/` 目录下）：

```bash
cargo check          # 快速类型检查
cargo test           # 运行单元测试
cargo clippy         # lint 检查
cargo fmt --check    # 校验格式
```

## 🤝 贡献

欢迎贡献！请阅读 [CONTRIBUTING.zh-CN.md](./CONTRIBUTING.zh-CN.md) 了解开发环境、提交规范与 PR 流程。参与即视为同意遵守 [行为准则](./CODE_OF_CONDUCT.zh-CN.md)。

## 🔒 安全

发现安全问题？**请勿直接创建公开的 GitHub Issue。** 负责任披露流程见 [SECURITY.zh-CN.md](./SECURITY.zh-CN.md)。

## 📄 许可证

[MIT](./LICENSE) © Peter Lee

Gitleaks Scanner 打包或调用 [gitleaks](https://github.com/gitleaks/gitleaks)（MIT）。本项目独立运作，与 gitleaks 团队无隶属关系。
