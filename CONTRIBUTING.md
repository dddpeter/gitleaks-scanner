# Contributing to Gitleaks Scanner

Thanks for your interest in contributing! This is a small project, so the process is lightweight.

## Development setup

You'll need:

- **Rust** ≥ 1.77.2 — https://rustup.rs
- **Node.js** ≥ 18
- **[gitleaks](https://github.com/gitleaks/gitleaks)** on your `PATH`
- **Tauri system deps** for your OS — see the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

```bash
git clone https://github.com/dddpeter/gitleaks-scanner.git
cd gitleaks-scanner
npm install
npm run tauri dev
```

## Project layout

```
src/              # Vue 3 frontend (TypeScript, Naive UI, Pinia)
  views/          # route-level pages
  components/     # reusable components
  stores/         # Pinia stores
src-tauri/
  src/
    commands/     # Tauri command handlers (frontend-facing API surface)
    db/           # SQLite data access layer (rusqlite)
    config.rs     # app paths & config loading
    scanner.rs    # regex/gitleaks helpers
    lib.rs        # Tauri app entrypoint, plugin & handler registration
  tauri.conf.json
```

## Before you submit a PR

Please make sure the following pass locally:

```bash
# Frontend
npm run build          # type-check (vue-tsc) + build
npm run lint           # eslint
npm run format:check   # prettier

# Backend (run from src-tauri/)
cargo fmt --check
cargo clippy --all-targets
cargo test --all
```

CI runs the same checks on every PR.

## Commit conventions

This project uses [Conventional Commits](https://www.conventionalcommits.org/). Start your commit subject with one of:

- `feat:` — a new feature
- `fix:` — a bug fix
- `refactor:` — code change that neither fixes a bug nor adds a feature
- `docs:` — documentation only
- `test:` — adding or correcting tests
- `chore:` — build, tooling, dependencies
- `style:` — formatting, whitespace (no code change)

Example: `feat: add CSV export filter by severity`

Keep the subject line ≤ 72 chars, imperative mood ("add" not "added").

## Pull requests

1. Fork & create a branch from `main`.
2. Make your change with focused commits.
3. Ensure CI is green.
4. Open a PR with a clear description of **what** changed and **why**.
5. For UI changes, attach a screenshot.

## Scope & roadmap

High-value areas where help is welcome:

- **i18n** — the UI is currently Chinese-only; help us extract strings and add locale files.
- **Cross-platform testing** — Windows / macOS verification (dev is primarily Linux).
- **Unit & integration tests** — especially around the scan engine and report generation.
- **Documentation** — English translation of UI labels, user guide.

## Reporting bugs

Open a [GitHub issue](https://github.com/dddpeter/gitleaks-scanner/issues) with:

- OS + version
- Gitleaks Scanner version
- Steps to reproduce
- Expected vs. actual behaviour
- Logs (from `~/.gitleaks-scanner/` if applicable)

**Do not include real secrets in bug reports.** Mask them first.
