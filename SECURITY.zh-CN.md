# 安全策略

[English](./SECURITY.md) | 简体中文

Gitleaks Scanner 处理潜在敏感数据：源代码、git 历史，以及 gitleaks 检测到的泄露凭据。我们严肃对待工具自身的安全问题。

## 报告漏洞

**请勿针对安全漏洞创建公开的 GitHub Issue。**

请通过 **GitHub Security Advisories** 私下报告：

1. 进入本仓库的 **Security** 标签页。
2. 点击 **Advisories → New draft advisory**（或访问 `https://github.com/dddpeter/gitleaks-scanner/security/advisories/new`）。
3. 描述问题、复现步骤与影响。

我们将在 **72 小时内** 确认收到报告，并根据严重程度在 **30 天内** 发布修复与披露。

如你愿意，也可发送邮件至维护者 **dddpeter@126.com**，主题包含 `[Gitleaks Scanner security]`。

## 受支持版本

仅最新发布分支会收到安全修复。

| 版本 | 是否支持 |
|------|----------|
| 最新 | ✅       |
| 更旧 | ❌       |

## 范围

**在范围内：**

- Gitleaks Scanner 自身的漏洞（Tauri 应用 + Rust 后端 + Vue 前端）。
- 由畸形 gitleaks 输出或恶意项目数据触发的崩溃或数据损坏。
- 导致密钥被工具本身泄露的问题（例如未脱敏写入意料之外的位置）。

**不在范围内：**

- [gitleaks](https://github.com/gitleaks/gitleaks) 本身的漏洞 —— 请向上游报告。
- 第三方依赖的漏洞 —— 请向对应上游报告，但也请告知我们以便升级。
- 在你无权测试的仓库上运行本工具所得的结果。

## 给用户的加固建议

- 对仓库的本地副本进行扫描，而非生产检出。
- `~/.gitleaks-scanner/scanner_app.db` 存储发现元数据（规则 ID、文件、行号、**已脱敏** 的密钥）。请用适当的文件系统权限保护它。
- CSV/HTML 报告默认对密钥脱敏，请勿覆盖此行为。若你 fork 代码，请确保在所有报告路径上保留 `mask_secret` 的应用。
