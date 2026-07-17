<div align="center">

<img src="./src-tauri/icons/icon.png" alt="Gitleaks Scanner Logo" width="160">

# Gitleaks Scanner

English | [简体中文](./README.zh-CN.md)

A cross-platform desktop GUI for [gitleaks](https://github.com/gitleaks/gitleaks) — scan Git repositories for leaked secrets, triage findings, assign them to teams, and export reports. Built with Tauri 2 (Rust) + Vue 3.

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](./LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.10-blue.svg)](https://tauri.app)
[![Vue](https://img.shields.io/badge/Vue-3.5-42b883.svg)](https://vuejs.org)

</div>

## ✨ Features

- **Project management** — bulk import projects (CSV or external SQLite DB), toggle which to scan, group by team.
- **Scan orchestration** — full-history (`git`) or fast (`--no-git`) modes, configurable concurrency, live progress, retry failed batches.
- **Findings triage** — filter by severity / project / rule / status, batch mark false-positive or confirmed, per-team assignment.
- **False-positive rules** — regex-based FP suppression, test-before-save, re-apply across historical findings.
- **AI pre-analysis** — optional OpenAI-compatible LLM endpoint to flag likely false positives and suggest assignees.
- **Dashboard & trend** — severity distribution, project distribution, leak trend over time.
- **History comparison** — diff current batch against a previous scan, drill into new/resolved findings.
- **Reports** — HTML (with masked secrets) and CSV exports, plus per-team xlsx assignment sheets.
- **Secret masking** — secrets are masked in all rendered reports (HTML & CSV) to avoid re-leaking them.

> 💡 The UI is currently in Chinese (zh-CN). Internationalization (i18n) is on the roadmap — see [Contributing](./CONTRIBUTING.md).

## 📸 Screenshots

<!-- TODO: add screenshots of Dashboard / Findings / Scan / Settings to docs/screenshots/ -->

## 🛠️ Tech stack

| Layer | Stack |
|-------|-------|
| Shell | [Tauri 2](https://tauri.app) (Rust) |
| Backend | Rust, tokio, rusqlite (bundled SQLite), reqwest, rust_xlsxwriter |
| Frontend | Vue 3.5 + TypeScript, Vite, Naive UI, Pinia, vue-router, ECharts |
| Scanner | [gitleaks](https://github.com/gitleaks/gitleaks) (external binary) |

## ✅ Prerequisites

- **Rust** ≥ 1.77.2 (with `cargo`) — https://rustup.rs
- **Node.js** ≥ 18 (with `npm`)
- **[gitleaks](https://github.com/gitleaks/gitleaks)** installed and on your `PATH` (or set its path in Settings)
- **System dependencies for Tauri** — see the [Tauri prerequisites guide](https://v2.tauri.app/start/prerequisites/) (e.g. `webkit2gtk` + `libayatana-appindicator` on Linux)

## 🚀 Getting started (development)

```bash
# 1. Install frontend dependencies
npm install

# 2. Run the desktop app in dev mode (launches Tauri + Vite)
npm run tauri dev
```

The app stores all of its data under `~/.gitleaks-scanner/`:

```
~/.gitleaks-scanner/
├── scanner_app.db   # SQLite database (projects, findings, settings, ...)
├── .env             # GitLab credentials (GITLAB_USER / GITLAB_TOKEN)
├── workspace/       # cloned repos for --no-git scans
└── reports/         # generated HTML / CSV / xlsx reports
```

### Configuration

1. Open the app → **Settings (设置)**.
2. Configure paths: scan workspace, report output dir, gitleaks binary, sonar-scanner (optional), concurrency, default scan mode.
3. Under **Environment variables**, set `GITLAB_USER` and `GITLAB_TOKEN` so the app can clone your private repos (for `--no-git` scans). These are written to `~/.gitleaks-scanner/.env`.
4. *(Optional)* Under **AI**, point to an OpenAI-compatible endpoint to enable false-positive prediction and assignee suggestions.

See [`.env.example`](./.env.example) for the environment variable template.

### Demo data (optional)

Want to explore the UI without setting up GitLab or running a real scan? The app
ships with a curated sample dataset (8 projects, 2 scan batches, ~30 findings
spanning all severities, false positives, AI predictions, and team assignments).

**Option A — one click (recommended):** launch the app, go to **Settings (设置)**,
click **"加载示例数据"** (Load sample data). It only loads into an empty database
and never overwrites real data.

**Option B — SQL import (for headless use):**

```bash
sqlite3 ~/.gitleaks-scanner/scanner_app.db < docs/sample_data.sql
```

Either way, the dashboard, findings, history comparison, false-positives, and
reports pages will all have data to show. To reset, delete
`~/.gitleaks-scanner/scanner_app.db` and restart the app.

## 📦 Building release packages

```bash
npm run tauri build
```

This produces native installers for your current OS (`.msi`/`.exe` on Windows, `.dmg`/`.app` on macOS, `.deb`/`.AppImage` on Linux) under `src-tauri/target/release/bundle/`.

## 🧪 Development scripts

```bash
npm run dev          # Vite dev server (frontend only)
npm run build        # Type-check (vue-tsc) + production frontend build
npm run tauri dev    # Full desktop app in dev mode
npm run tauri build  # Build native release packages
```

Rust-side, from `src-tauri/`:

```bash
cargo check          # fast type-check
cargo test           # run unit tests
cargo clippy         # lint
cargo fmt --check    # verify formatting
```

## 🤝 Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](./CONTRIBUTING.md) for development setup, commit conventions, and the PR workflow. By participating you agree to follow the [Code of Conduct](./CODE_OF_CONDUCT.md).

## 🔒 Security

Found a security issue? **Please do not open a public GitHub issue.** See [SECURITY.md](./SECURITY.md) for responsible disclosure.

## 📄 License

[MIT](./LICENSE) © Peter Lee

Gitleaks Scanner bundles or calls [gitleaks](https://github.com/gitleaks/gitleaks) (MIT). This project is independent and not affiliated with the gitleaks team.
