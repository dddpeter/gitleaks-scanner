# 贡献指南（Gitleaks Scanner）

感谢你有兴趣为本项目做贡献！这是一个小型项目，流程因此比较轻量。

[English](./CONTRIBUTING.md) | 简体中文

## 开发环境

你需要准备：

- **Rust** ≥ 1.77.2 —— https://rustup.rs
- **Node.js** ≥ 18
- **[gitleaks](https://github.com/gitleaks/gitleaks)** 位于 `PATH` 中
- **Tauri 系统依赖** —— 参见 [Tauri 前置依赖](https://v2.tauri.app/start/prerequisites/)

```bash
git clone https://github.com/dddpeter/gitleaks-scanner.git
cd gitleaks-scanner
npm install
npm run tauri dev
```

## 项目结构

```
src/              # Vue 3 前端（TypeScript、Naive UI、Pinia）
  views/          # 路由级页面
  components/     # 可复用组件
  stores/         # Pinia 状态管理
src-tauri/
  src/
    commands/     # Tauri 命令处理器（前端可调用的 API 层）
    db/           # SQLite 数据访问层（rusqlite）
    config.rs     # 应用路径与配置加载
    scanner.rs    # 正则/gitleaks 辅助函数
    lib.rs        # Tauri 应用入口、插件与 handler 注册
  tauri.conf.json
```

## 提交 PR 前

请确保本地通过以下检查：

```bash
# 前端
npm run build          # 类型检查（vue-tsc）+ 构建
npm run lint           # eslint
npm run format:check   # prettier

# 后端（在 src-tauri/ 目录下执行）
cargo fmt --check
cargo clippy --all-targets
cargo test --all
```

CI 会在每个 PR 上运行相同的检查。

## 提交规范

本项目使用 [Conventional Commits](https://www.conventionalcommits.org/)。提交信息以以下前缀开头：

- `feat:` —— 新功能
- `fix:` —— Bug 修复
- `refactor:` —— 既非修 Bug 也非加功能的代码改动
- `docs:` —— 仅文档
- `test:` —— 新增或修正测试
- `chore:` —— 构建、工具、依赖
- `style:` —— 格式化、空白（无代码逻辑变更）

示例：`feat: 新增按严重度导出 CSV 的过滤功能`

标题行保持在 72 字符以内，使用祈使语气。

## 提交 Pull Request

1. Fork 并从 `main` 创建分支。
2. 用聚焦的 commit 完成改动。
3. 确保 CI 通过。
4. 开 PR，清晰描述 **改了什么** 以及 **为什么**。
5. 涉及 UI 改动请附截图。

## 范围与路线图

欢迎在以下方向贡献力量：

- **国际化（i18n）** —— 当前界面仅中文；帮助抽取字符串并新增 locale 文件。
- **跨平台测试** —— Windows / macOS 验证（目前主要在 Linux 上开发）。
- **单元与集成测试** —— 尤其是扫描引擎与报告生成。
- **文档** —— UI 文案英文化、用户指南。

## 报告 Bug

请创建 [GitHub Issue](https://github.com/dddpeter/gitleaks-scanner/issues) 并包含：

- 操作系统及版本
- Gitleaks Scanner 版本
- 复现步骤
- 预期与实际行为
- 日志（如有，来自 `~/.gitleaks-scanner/`）

**请勿在 Bug 报告中包含真实密钥。** 请先脱敏。
