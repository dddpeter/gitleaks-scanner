# Security Policy

Gitleaks Scanner processes potentially sensitive data: source code, git history, and leaked
credentials detected by gitleaks. We take security issues in the tool itself seriously.

## Reporting a vulnerability

**Please do NOT open a public GitHub issue for security vulnerabilities.**

Instead, report them privately via **GitHub Security Advisories**:

1. Go to the **Security** tab of this repository.
2. Click **Advisories → New draft advisory** (or `https://github.com/dddpeter/gitleaks-scanner/security/advisories/new`).
3. Describe the issue, reproduction steps, and impact.

We aim to acknowledge reports within **72 hours** and to publish a fix with disclosure within **30 days**, depending on severity.

If you prefer, you may also email the maintainer at **dddpeter@126.com** with `[Gitleaks Scanner security]` in the subject.

## Supported versions

Only the latest release line receives security fixes.

| Version | Supported |
|---------|-----------|
| latest  | ✅        |
| older   | ❌        |

## Scope

In scope:

- Vulnerabilities in Gitleaks Scanner itself (the Tauri app + Rust backend + Vue frontend).
- Crashes or data corruption triggered by malformed gitleaks output or malicious project data.
- Issues that cause secrets to be leaked **by the tool** (e.g. written unmasked to unexpected locations).

Out of scope:

- Vulnerabilities in [gitleaks](https://github.com/gitleaks/gitleaks) itself — report those upstream.
- Vulnerabilities in third-party dependencies — report upstream, but please also tell us so we can bump.
- Findings from running this tool against repos you do not own or are not authorized to test.

## Hardening tips for users

- Run scans against a local copy of the repo, not a production checkout.
- The database at `~/.gitleaks-scanner/scanner_app.db` stores finding metadata (rule id, file, line, **masked** secret). Protect it with appropriate filesystem permissions.
- CSV/HTML reports mask secrets by default; do not override this. If you fork the code, keep `mask_secret` applied on all report paths.
