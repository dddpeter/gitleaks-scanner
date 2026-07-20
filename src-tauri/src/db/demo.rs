//! Demo data seeder — populates an empty database with a realistic sample
//! dataset so users can explore every page of the app without running a real
//! gitleaks scan.
//!
//! Idempotent: `seed_demo_data()` is a no-op once findings already exist, so
//! it never clobbers real data. Re-seeding requires wiping the DB first.

use super::Database;

/// A single demo finding with explicit batch/project ids (for stable FK refs).
struct DemoFinding {
    batch_id: i64,
    project_id: i64,
    rule_id: &'static str,
    file_path: &'static str,
    start_line: i64,
    end_line: i64,
    secret: &'static str,
    author: &'static str,
    commit_sha: &'static str,
    commit_date: &'static str,
    commit_msg: &'static str,
    entropy: f64,
    severity: &'static str,
    days_ago: i64,
    is_fp: bool,
    fp_rule: &'static str,
    reviewed: bool,
    ai_confidence: &'static str,
    assignee_id: i64,
}

impl Database {
    /// Load a curated demo dataset. Returns a JSON summary on success.
    ///
    /// Safety: this is a no-op if the `findings` table already has rows,
    /// guaranteeing it can never overwrite real scan data.
    pub fn seed_demo_data(&self) -> Result<serde_json::Value, String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;

        // Guard: never overwrite existing data.
        let existing: i64 = conn
            .query_row("SELECT COUNT(*) FROM findings", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if existing > 0 {
            return Err(
                "Database already contains findings; demo data can only be loaded into an empty \
                 database. Remove ~/.gitleaks-scanner/scanner_app.db first to reset."
                    .to_string(),
            );
        }

        let tx = conn.transaction().map_err(|e| e.to_string())?;

        // 1. Projects (8, across 3 systems) — ids assigned explicitly for stable FK refs.
        let projects: &[(i64, &str, &str, &str, &str)] = &[
            (
                1,
                "shop-web",
                "checkout-service",
                "https://example.com/shop/checkout.git",
                "Storefront",
            ),
            (
                2,
                "shop-web",
                "payment-gateway",
                "https://example.com/shop/payment.git",
                "Storefront",
            ),
            (
                3,
                "shop-web",
                "user-auth",
                "https://example.com/shop/auth.git",
                "Storefront",
            ),
            (
                4,
                "shop-api",
                "order-backend",
                "https://example.com/api/orders.git",
                "Backend",
            ),
            (
                5,
                "shop-api",
                "inventory",
                "https://example.com/api/inventory.git",
                "Backend",
            ),
            (
                6,
                "data-pipeline",
                "etl-jobs",
                "https://example.com/data/etl.git",
                "Data",
            ),
            (
                7,
                "data-pipeline",
                "analytics",
                "https://example.com/data/analytics.git",
                "Data",
            ),
            (
                8,
                "mobile-app",
                "ios-client",
                "https://example.com/mobile/ios.git",
                "Mobile",
            ),
        ];
        for (id, sys, sv, url, team) in projects {
            tx.execute(
                "INSERT INTO projects (id, sys_name, sv_name, git_url, is_enabled, team_name) \
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                rusqlite::params![id, sys, sv, url, team],
            )
            .map_err(|e| e.to_string())?;
        }

        // 2. Two batches scanning overlapping projects (enables History comparison).
        tx.execute(
            "INSERT INTO scan_batches (id, batch_name, scan_mode, status, started_at, finished_at, created_at) \
             VALUES (1, 'Baseline sweep', 'full', 'done', '2026-06-20 09:00:00', '2026-06-20 09:42:11', '2026-06-20 09:00:00')",
            [],
        ).map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO scan_batches (id, batch_name, scan_mode, status, started_at, finished_at, created_at) \
             VALUES (2, 'Follow-up rescan', 'full', 'done', '2026-07-10 14:00:00', '2026-07-10 14:28:05', '2026-07-10 14:00:00')",
            [],
        ).map_err(|e| e.to_string())?;

        // 3. Tasks: batch 1 scans all 8 projects; batch 2 rescans 4 of them.
        insert_task(
            &tx,
            1,
            1,
            1,
            "https://example.com/shop/checkout.git",
            "done",
            8,
        )?;
        insert_task(
            &tx,
            2,
            1,
            2,
            "https://example.com/shop/payment.git",
            "done",
            5,
        )?;
        insert_task(&tx, 3, 1, 3, "https://example.com/shop/auth.git", "done", 7)?;
        insert_task(
            &tx,
            4,
            1,
            4,
            "https://example.com/api/orders.git",
            "done",
            4,
        )?;
        insert_task(
            &tx,
            5,
            1,
            5,
            "https://example.com/api/inventory.git",
            "done",
            2,
        )?;
        insert_task(&tx, 6, 1, 6, "https://example.com/data/etl.git", "done", 6)?;
        insert_task(
            &tx,
            7,
            1,
            7,
            "https://example.com/data/analytics.git",
            "done",
            3,
        )?;
        insert_task(
            &tx,
            8,
            1,
            8,
            "https://example.com/mobile/ios.git",
            "failed",
            0,
        )?;
        insert_task(
            &tx,
            9,
            2,
            1,
            "https://example.com/shop/checkout.git",
            "done",
            4,
        )?;
        insert_task(
            &tx,
            10,
            2,
            2,
            "https://example.com/shop/payment.git",
            "done",
            2,
        )?;
        insert_task(
            &tx,
            11,
            2,
            4,
            "https://example.com/api/orders.git",
            "done",
            2,
        )?;
        insert_task(&tx, 12, 2, 6, "https://example.com/data/etl.git", "done", 3)?;

        // 4. Findings — curated rows spanning both batches, all severities, some FP, some AI-analyzed.
        let findings = build_demo_findings();
        let mut next_finding_id: i64 = 1;
        for f in &findings {
            // created_at: spread across the last 30 days for the trend chart.
            let created_at = format!("datetime('now', '-{} days')", f.days_ago);
            let task_id = pick_task(f.batch_id, f.project_id);
            let fp_predicted = if f.ai_confidence.is_empty() {
                0
            } else if f.is_fp {
                1
            } else {
                2
            };
            let fp_reason = if f.ai_confidence.is_empty() {
                ""
            } else {
                "flagged by AI pre-analysis"
            };
            tx.execute(
                "INSERT INTO findings (
                    id, task_id, project_id, batch_id, rule_id, severity, file_path,
                    start_line, end_line, secret, author, commit_sha, commit_date,
                    commit_msg, entropy, is_false_positive, fp_rule, reviewed, created_at,
                    ai_confidence, assignee_predicted, fp_predicted, fp_reason
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                    ?17, ?18, ?19, ?20, ?21, ?22, ?23
                )",
                rusqlite::params![
                    next_finding_id,
                    task_id,
                    f.project_id,
                    f.batch_id,
                    f.rule_id,
                    f.severity,
                    f.file_path,
                    f.start_line,
                    f.end_line,
                    f.secret,
                    f.author,
                    f.commit_sha,
                    f.commit_date,
                    f.commit_msg,
                    f.entropy,
                    f.is_fp as i64,
                    f.fp_rule,
                    f.reviewed as i64,
                    created_at,
                    f.ai_confidence,
                    f.assignee_id,
                    fp_predicted,
                    fp_reason,
                ],
            )
            .map_err(|e| e.to_string())?;

            // Create an assignment for reviewed, non-FP findings that have an assignee.
            if f.reviewed && !f.is_fp && f.assignee_id > 0 {
                tx.execute(
                    "INSERT OR IGNORE INTO assignments (finding_id, assignee_id, assigned_by, note) \
                     VALUES (?1, ?2, 'demo', 'assigned during triage')",
                    rusqlite::params![next_finding_id, f.assignee_id],
                )
                .map_err(|e| e.to_string())?;
            }
            next_finding_id += 1;
        }

        // 5. A couple of team default assignees so auto-assign has data.
        tx.execute(
            "INSERT OR IGNORE INTO team_default_assignees (team_name, assignee_id, note) \
             VALUES ('Storefront', 1, 'default reviewer'), ('Backend', 2, 'default reviewer')",
            [],
        )
        .map_err(|e| e.to_string())?;

        tx.commit().map_err(|e| e.to_string())?;

        Ok(serde_json::json!({
            "projects": projects.len(),
            "batches": 2,
            "findings": findings.len(),
        }))
    }
}

/// Insert one scan_task row with consistent fields.
fn insert_task(
    tx: &rusqlite::Transaction<'_>,
    id: i64,
    batch_id: i64,
    project_id: i64,
    git_url: &str,
    status: &str,
    raw: i64,
) -> Result<(), String> {
    let exit_code = if status == "failed" { 1 } else { 0 };
    tx.execute(
        "INSERT INTO scan_tasks (id, batch_id, project_id, git_url, scan_mode, status, \
         sonar_exit, gitleaks_exit, raw_count, valid_count, error_msg, started_at, finished_at) \
         VALUES (?1, ?2, ?3, ?4, 'full', ?5, ?6, ?6, ?7, ?7, ?8, datetime('now','-30 days'), datetime('now','-30 days'))",
        rusqlite::params![
            id,
            batch_id,
            project_id,
            git_url,
            status,
            exit_code,
            raw,
            if status == "failed" { "gitleaks binary not found" } else { "" },
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Map (batch_id, project_id) to the demo task id we created above.
fn pick_task(batch_id: i64, project_id: i64) -> i64 {
    match (batch_id, project_id) {
        (1, 1) => 1,
        (1, 2) => 2,
        (1, 3) => 3,
        (1, 4) => 4,
        (1, 5) => 5,
        (1, 6) => 6,
        (1, 7) => 7,
        (1, 8) => 8,
        (2, 1) => 9,
        (2, 2) => 10,
        (2, 4) => 11,
        (2, 6) => 12,
        _ => 1,
    }
}

/// Build the curated findings list. Each entry exercises a specific UI state:
/// high/medium/low severity, false positives (auto + manual), AI predictions,
/// reviewed-with-assignment, and pending triage.
fn build_demo_findings() -> Vec<DemoFinding> {
    // Clippy/lint: use a builder closure to keep the call sites compact.
    let f = |batch_id: i64,
             project_id: i64,
             rule_id: &'static str,
             file_path: &'static str,
             start_line: i64,
             secret: &'static str,
             author: &'static str,
             commit_sha: &'static str,
             commit_date: &'static str,
             commit_msg: &'static str,
             entropy: f64,
             severity: &'static str,
             days_ago: i64,
             is_fp: bool,
             fp_rule: &'static str,
             reviewed: bool,
             ai_confidence: &'static str,
             assignee_id: i64| {
        DemoFinding {
            batch_id,
            project_id,
            rule_id,
            file_path,
            start_line,
            end_line: start_line,
            secret,
            author,
            commit_sha,
            commit_date,
            commit_msg,
            entropy,
            severity,
            days_ago,
            is_fp,
            fp_rule,
            reviewed,
            ai_confidence,
            assignee_id,
        }
    };

    vec![
        // ===== Batch 1: Baseline sweep (projects 1–8) =====
        // HIGH — AWS / GitHub / Stripe keys (populate the HIGH stat card + pie).
        f(
            1,
            1,
            "aws-access-token",
            "src/config/aws.js",
            12,
            "AKIAIOSFODNN7EXAMPLE",
            "alice",
            "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2",
            "2026-06-15T10:23:00Z",
            "add aws sdk init",
            4.2,
            "high",
            28,
            false,
            "",
            true,
            "high",
            1,
        ),
        f(
            1,
            2,
            "aws-secret-key",
            "deploy/terraform/main.tf",
            45,
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "bob",
            "b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3",
            "2026-06-14T08:11:00Z",
            "configure s3 backend",
            5.1,
            "high",
            27,
            false,
            "",
            true,
            "high",
            2,
        ),
        f(
            1,
            3,
            "github-token",
            ".github/workflows/ci.yml",
            8,
            "ghp_ABCDEFghijkl0123456789ABCDEFGHIJ",
            "carol",
            "c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4",
            "2026-06-13T16:45:00Z",
            "ci: pin action versions",
            3.8,
            "high",
            26,
            false,
            "",
            false,
            "medium",
            3,
        ),
        f(
            1,
            4,
            "generic-api-key",
            "src/services/stripe.ts",
            23,
            "rk_live_STRIPE_PLACEHOLDER_KEY_0000",
            "dave",
            "d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5",
            "2026-06-12T11:30:00Z",
            "integrate stripe checkout",
            4.6,
            "high",
            25,
            false,
            "",
            true,
            "",
            0,
        ),
        // MEDIUM — passwords / JWT / JDBC (populate MEDIUM bucket).
        f(
            1,
            1,
            "password",
            "config/database.yml",
            7,
            "password: SuperSecret123!",
            "alice",
            "e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6",
            "2026-06-11T09:00:00Z",
            "db config",
            3.2,
            "medium",
            24,
            false,
            "",
            true,
            "medium",
            1,
        ),
        f(
            1,
            2,
            "jwt",
            "src/auth/middleware.js",
            34,
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.signature",
            "bob",
            "f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b",
            "2026-06-10T14:22:00Z",
            "add jwt auth middleware",
            4.0,
            "medium",
            23,
            false,
            "",
            false,
            "",
            0,
        ),
        f(
            1,
            4,
            "jdbc-url",
            "src/main/resources/application.properties",
            5,
            "jdbc:postgresql://db:5432/app?user=admin&password=hunter2",
            "carol",
            "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1",
            "2026-06-09T10:15:00Z",
            "spring datasource config",
            3.5,
            "medium",
            22,
            false,
            "",
            true,
            "low",
            2,
        ),
        // FP — auto-detected by built-in FP rules (populate FalsePositives view).
        f(
            1,
            3,
            "generic-secret",
            ".env.example",
            3,
            "API_KEY=YOUR_TOKEN",
            "dave",
            "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2",
            "2026-06-08T12:00:00Z",
            "add env template",
            2.1,
            "medium",
            21,
            true,
            "placeholder_token",
            true,
            "high",
            0,
        ),
        f(
            1,
            1,
            "generic-api-key",
            "test/fixtures/secrets.json",
            2,
            "test-secret-key-1234567890",
            "alice",
            "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3",
            "2026-06-07T08:30:00Z",
            "add test fixtures",
            2.8,
            "high",
            20,
            true,
            "placeholder_token",
            true,
            "high",
            0,
        ),
        f(
            1,
            5,
            "private-key",
            "docs/setup.md",
            22,
            "-----BEGIN RSA PRIVATE KEY-----fake",
            "erin",
            "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4",
            "2026-06-06T15:00:00Z",
            "docs: setup guide",
            4.5,
            "high",
            19,
            true,
            "jsencrypt_template",
            true,
            "",
            0,
        ),
        // FP — manually flagged (no fp_rule).
        f(
            1,
            4,
            "generic-api-key",
            "src/constants/keys.ts",
            4,
            "const DEMO_KEY = 'demodemodemodemo'",
            "dave",
            "a1b2c3a1b2c3a1b2c3a1b2c3a1b2c3a1b2c3a1b2",
            "2026-06-03T13:20:00Z",
            "add demo constants",
            1.9,
            "high",
            16,
            true,
            "",
            true,
            "",
            0,
        ),
        // More HIGH across other projects.
        f(
            1,
            6,
            "aws-access-token",
            "etl/config.py",
            9,
            "AKIAI44QH8DHBEXAMPLE",
            "erin",
            "b2c3d4b2c3d4b2c3d4b2c3d4b2c3d4b2c3d4b2c3",
            "2026-06-02T10:00:00Z",
            "etl aws creds",
            4.1,
            "high",
            15,
            false,
            "",
            true,
            "high",
            4,
        ),
        f(
            1,
            7,
            "generic-api-key",
            ".gitlab-ci.yml",
            12,
            "GITLAB_PLACEHOLDER_TOKEN_0000",
            "alice",
            "c3d4e5c3d4e5c3d4e5c3d4e5c3d4e5c3d4e5c3d4",
            "2026-06-01T16:10:00Z",
            "ci: gitlab token",
            3.7,
            "high",
            14,
            false,
            "",
            false,
            "",
            0,
        ),
        f(
            1,
            6,
            "slack-token",
            "etl/notify/slack.py",
            6,
            "xoxb-EXAMPLE0000000000-0000000000000-PlaceHolderFakeKey00",
            "bob",
            "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5",
            "2026-06-05T11:45:00Z",
            "slack integration",
            3.9,
            "high",
            18,
            false,
            "",
            false,
            "medium",
            3,
        ),
        // MEDIUM across other projects.
        f(
            1,
            7,
            "jwt",
            "analytics/auth.go",
            18,
            "eyJ0eXAiOiJKV1QiLCJhbGciOiJFUzI1NiJ9.fake.sig",
            "bob",
            "d4e5f6d4e5f6d4e5f6d4e5f6d4e5f6d4e5f6d4e5",
            "2026-05-30T09:45:00Z",
            "analytics auth",
            3.6,
            "medium",
            12,
            false,
            "",
            true,
            "low",
            5,
        ),
        f(
            1,
            5,
            "ssh-key",
            "docker/known_hosts",
            1,
            "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQC...",
            "carol",
            "e5f6a1e5f6a1e5f6a1e5f6a1e5f6a1e5f6a1e5f6",
            "2026-05-29T14:30:00Z",
            "docker ssh config",
            4.3,
            "medium",
            11,
            false,
            "",
            false,
            "",
            0,
        ),
        f(
            1,
            2,
            "generic-api-key",
            "payment/lib/stripe.rb",
            27,
            "rk_test_STRIPE_PLACEHOLDER_KEY_0000",
            "dave",
            "f6a1b2f6a1b2f6a1b2f6a1b2f6a1b2f6a1b2f6a1",
            "2026-05-28T11:00:00Z",
            "stripe test key",
            3.4,
            "high",
            10,
            false,
            "",
            true,
            "medium",
            1,
        ),
        // FP — masked secret.
        f(
            1,
            6,
            "generic-secret",
            "etl/secrets.yaml",
            4,
            "api_key: ****************************************",
            "erin",
            "a1a1b2a1a1b2a1a1b2a1a1b2a1a1b2a1a1b2a1a1",
            "2026-05-27T08:20:00Z",
            "masked secrets file",
            2.0,
            "medium",
            9,
            true,
            "masked_secret",
            true,
            "high",
            0,
        ),
        // LOW-ish — a generic rule_id that falls to low severity by classify_severity.
        f(
            1,
            3,
            "src/utils/logger.ts",
            "src/utils/logger.ts",
            5,
            "logrocket_token_xyz1234567890",
            "alice",
            "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1",
            "2026-05-26T13:00:00Z",
            "add logrocket",
            2.6,
            "low",
            8,
            false,
            "",
            false,
            "",
            0,
        ),
        // ===== Batch 2: Follow-up rescan (projects 1, 2, 4, 6) — fewer findings → History shows resolution =====
        // Project 1 (checkout): 4 findings (was 8 in batch 1).
        f(
            2,
            1,
            "aws-access-token",
            "src/config/aws.js",
            12,
            "AKIAIOSFODNN7EXAMPLE",
            "alice",
            "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2",
            "2026-07-09T10:00:00Z",
            "add aws sdk init",
            4.2,
            "high",
            7,
            false,
            "",
            true,
            "high",
            1,
        ),
        f(
            2,
            1,
            "github-token",
            ".github/workflows/deploy.yml",
            14,
            "ghp_newTokenXYZabcdefg1234567890ABCDEF",
            "carol",
            "c3d4newc3d4newc3d4newc3d4newc3d4newc3d4",
            "2026-07-08T15:00:00Z",
            "deploy workflow",
            3.9,
            "high",
            6,
            false,
            "",
            false,
            "medium",
            3,
        ),
        f(
            2,
            1,
            "password",
            "src/auth/helpers.js",
            8,
            "const fallbackPwd = 'letmein2024'",
            "bob",
            "e5f6newe5f6newe5f6newe5f6newe5f6newe5f6",
            "2026-07-07T09:15:00Z",
            "auth helpers",
            2.7,
            "medium",
            5,
            false,
            "",
            true,
            "low",
            2,
        ),
        f(
            2,
            1,
            "generic-api-key",
            "src/config/keys.json",
            3,
            "{\"key\": \"YOUR_TOKEN\"}",
            "dave",
            "d4e5newd4e5newd4e5newd4e5newd4e5newd4e5",
            "2026-07-06T11:00:00Z",
            "key config",
            2.3,
            "high",
            4,
            true,
            "placeholder_token",
            true,
            "high",
            0,
        ),
        // Project 2 (payment): 2 findings (was 5).
        f(
            2,
            2,
            "aws-secret-key",
            "deploy/terraform/secrets.tf",
            20,
            "wJalrXUtnFEMI_K7MDENG_bPxRfiCYEXAMPLE",
            "bob",
            "f6a1newf6a1newf6a1newf6a1newf6a1newf6a1",
            "2026-07-05T08:40:00Z",
            "secrets tf",
            4.8,
            "high",
            3,
            false,
            "",
            true,
            "high",
            2,
        ),
        f(
            2,
            2,
            "generic-api-key",
            "payment/config/stripe.ts",
            11,
            "rk_live_STRIPE_PLACEHOLDER_KEY_1111",
            "dave",
            "a1b2newa1b2newa1b2newa1b2newa1b2newa1b2",
            "2026-07-04T13:25:00Z",
            "stripe live key",
            4.7,
            "high",
            2,
            false,
            "",
            false,
            "medium",
            1,
        ),
        // Project 4 (orders): 2 findings (was 4).
        f(
            2,
            4,
            "jwt",
            "orders/src/middleware/auth.js",
            22,
            "eyJhbGciOiJSUzI1NiIsImtpZCI6IjEyMzQ1Njc4OSJ9.abc.def",
            "carol",
            "b2c3newb2c3newb2c3newb2c3newb2c3newb2c3",
            "2026-07-03T10:10:00Z",
            "orders jwt",
            4.1,
            "medium",
            2,
            false,
            "",
            true,
            "",
            2,
        ),
        f(
            2,
            4,
            "password",
            "orders/config.ini",
            5,
            "db_password = changemeNOW456",
            "carol",
            "c3d4newc3d4newc3d4newc3d4newc3d4newc3d4",
            "2026-07-02T09:00:00Z",
            "orders config",
            3.3,
            "medium",
            1,
            false,
            "",
            false,
            "low",
            4,
        ),
        // Project 6 (etl): 3 findings (was 6).
        f(
            2,
            6,
            "aws-access-token",
            "etl/aws/config.py",
            14,
            "AKIAI44QH8DHBEXAMPLE",
            "erin",
            "d4e5newd4e5newd4e5newd4e5newd4e5newd4e5",
            "2026-07-01T14:00:00Z",
            "etl aws config",
            4.0,
            "high",
            1,
            false,
            "",
            true,
            "high",
            4,
        ),
        f(
            2,
            6,
            "generic-secret",
            "etl/secrets.env",
            2,
            "API_KEY=****************************************",
            "erin",
            "e5f6newe5f6newe5f6newe5f6newe5f6newe5f6",
            "2026-06-30T08:00:00Z",
            "masked secrets",
            2.0,
            "medium",
            1,
            true,
            "masked_secret",
            true,
            "high",
            0,
        ),
        f(
            2,
            6,
            "slack-token",
            "etl/notify/slack.py",
            9,
            "xoxb-EXAMPLE1111111111-1111111111111-PlaceHolderFakeKey11",
            "erin",
            "f6a1newf6a1newf6a1newf6a1newf6a1newf6a1",
            "2026-06-29T11:30:00Z",
            "etl slack notify",
            3.8,
            "high",
            1,
            false,
            "",
            false,
            "medium",
            5,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seed into a temp-file database and assert the full FK chain is populated
    /// consistently. Catches: schema drift, FK violations, missing demo rows.
    #[test]
    fn seed_demo_data_populates_all_tables() {
        let tmp = std::env::temp_dir().join(format!(
            "gitleaks-demo-test-{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = Database::new(tmp.to_str().unwrap()).unwrap();
        db.seed_team_members().unwrap();

        let summary = db.seed_demo_data().unwrap();
        assert_eq!(summary["projects"], 8, "expected 8 demo projects");
        assert_eq!(summary["batches"], 2, "expected 2 demo batches");

        let conn = db.conn.lock().unwrap();
        let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };

        assert_eq!(count("SELECT COUNT(*) FROM projects"), 8);
        assert_eq!(count("SELECT COUNT(*) FROM scan_batches"), 2);
        assert_eq!(count("SELECT COUNT(*) FROM scan_tasks"), 12);
        let findings = count("SELECT COUNT(*) FROM findings");
        assert!(
            findings >= 30,
            "expected ~30+ demo findings, got {}",
            findings
        );

        // Every severity bucket is populated (Dashboard pie chart needs this).
        assert!(count("SELECT COUNT(*) FROM findings WHERE severity='high'") > 0);
        assert!(count("SELECT COUNT(*) FROM findings WHERE severity='medium'") > 0);
        assert!(count("SELECT COUNT(*) FROM findings WHERE severity='low'") > 0);

        // FP coverage (FalsePositives view needs both auto and manual).
        assert!(
            count("SELECT COUNT(*) FROM findings WHERE is_false_positive=1 AND fp_rule!=''") > 0,
            "need auto-FP findings (fp_rule set)"
        );
        assert!(count("SELECT COUNT(*) FROM findings WHERE is_false_positive=1 AND (fp_rule='' OR fp_rule IS NULL)") > 0,
            "need manually-flagged FP findings (fp_rule empty)");

        // FK integrity: no finding references a missing project/batch/task.
        assert_eq!(count("SELECT COUNT(*) FROM findings f LEFT JOIN projects p ON f.project_id=p.id WHERE p.id IS NULL"), 0);
        assert_eq!(count("SELECT COUNT(*) FROM findings f LEFT JOIN scan_batches b ON f.batch_id=b.id WHERE b.id IS NULL"), 0);
        assert_eq!(count("SELECT COUNT(*) FROM findings f LEFT JOIN scan_tasks t ON f.task_id=t.id WHERE t.id IS NULL"), 0);

        // Assignments reference valid findings + team members.
        assert_eq!(count("SELECT COUNT(*) FROM assignments a LEFT JOIN findings f ON a.finding_id=f.id WHERE f.id IS NULL"), 0);
        assert_eq!(count("SELECT COUNT(*) FROM assignments a LEFT JOIN team_members m ON a.assignee_id=m.id WHERE m.id IS NULL"), 0);

        drop(conn);
        let _ = std::fs::remove_file(&tmp);
    }

    /// Re-seeding into a non-empty DB must be rejected (no clobbering).
    #[test]
    fn seed_demo_data_refuses_on_nonempty_db() {
        let tmp = std::env::temp_dir().join(format!(
            "gitleaks-demo-idem-{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = Database::new(tmp.to_str().unwrap()).unwrap();
        db.seed_team_members().unwrap();
        db.seed_demo_data().unwrap();

        let second = db.seed_demo_data();
        assert!(second.is_err(), "second seed must be rejected");
        assert!(
            second.unwrap_err().contains("already contains findings"),
            "error must explain the guard"
        );

        let _ = std::fs::remove_file(&tmp);
    }
}
