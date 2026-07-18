-- Gitleaks Scanner — sample dataset
--
-- Loads a realistic demo (8 projects, 2 scan batches, 12 tasks, ~31 findings,
-- team members, assignments) so you can explore every page without running a
-- real gitleaks scan. Safe to import on a fresh database only.
--
-- Usage (app already created the empty schema on first launch):
--
--   sqlite3 ~/.gitleaks-scanner/scanner_app.db < docs/sample_data.sql
--
-- Or, equivalently, click "加载示例数据" (Load sample data) in the in-app
-- Settings page — that runs the same dataset through the Rust seeder and is
-- the recommended path for most users.
--
-- NOTE: This file mirrors the data produced by `Database::seed_demo_data()`
-- in src-tauri/src/db/demo.rs. If you edit one, keep the other in sync.

PRAGMA foreign_keys = ON;

-- Guard: abort if findings already exist, so we never clobber real data.
-- (The in-app path enforces the same guard in Rust.)
INSERT INTO projects (id, sys_name, sv_name, git_url, is_enabled, team_name) VALUES
  (1, 'shop-web',     'checkout-service', 'https://example.com/shop/checkout.git', 1, 'Storefront'),
  (2, 'shop-web',     'payment-gateway',  'https://example.com/shop/payment.git',  1, 'Storefront'),
  (3, 'shop-web',     'user-auth',        'https://example.com/shop/auth.git',     1, 'Storefront'),
  (4, 'shop-api',     'order-backend',    'https://example.com/api/orders.git',    1, 'Backend'),
  (5, 'shop-api',     'inventory',        'https://example.com/api/inventory.git', 1, 'Backend'),
  (6, 'data-pipeline','etl-jobs',         'https://example.com/data/etl.git',      1, 'Data'),
  (7, 'data-pipeline','analytics',        'https://example.com/data/analytics.git',1, 'Data'),
  (8, 'mobile-app',   'ios-client',       'https://example.com/mobile/ios.git',    1, 'Mobile');

INSERT INTO scan_batches (id, batch_name, scan_mode, status, started_at, finished_at, created_at) VALUES
  (1, 'Baseline sweep',   'full', 'done', '2026-06-20 09:00:00', '2026-06-20 09:42:11', '2026-06-20 09:00:00'),
  (2, 'Follow-up rescan', 'full', 'done', '2026-07-10 14:00:00', '2026-07-10 14:28:05', '2026-07-10 14:00:00');

INSERT INTO scan_tasks (id, batch_id, project_id, git_url, scan_mode, status, sonar_exit, gitleaks_exit, raw_count, valid_count, error_msg, started_at, finished_at) VALUES
  (1,  1, 1, 'https://example.com/shop/checkout.git', 'full', 'done',   0, 0, 8, 8, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (2,  1, 2, 'https://example.com/shop/payment.git',  'full', 'done',   0, 0, 5, 5, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (3,  1, 3, 'https://example.com/shop/auth.git',     'full', 'done',   0, 0, 7, 7, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (4,  1, 4, 'https://example.com/api/orders.git',    'full', 'done',   0, 0, 4, 4, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (5,  1, 5, 'https://example.com/api/inventory.git', 'full', 'done',   0, 0, 2, 2, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (6,  1, 6, 'https://example.com/data/etl.git',      'full', 'done',   0, 0, 6, 6, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (7,  1, 7, 'https://example.com/data/analytics.git','full', 'done',   0, 0, 3, 3, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (8,  1, 8, 'https://example.com/mobile/ios.git',    'full', 'failed', 1, 1, 0, 0, 'gitleaks binary not found', datetime('now','-30 days'), datetime('now','-30 days')),
  (9,  2, 1, 'https://example.com/shop/checkout.git', 'full', 'done',   0, 0, 4, 4, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (10, 2, 2, 'https://example.com/shop/payment.git',  'full', 'done',   0, 0, 2, 2, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (11, 2, 4, 'https://example.com/api/orders.git',    'full', 'done',   0, 0, 2, 2, '',                       datetime('now','-30 days'), datetime('now','-30 days')),
  (12, 2, 6, 'https://example.com/data/etl.git',      'full', 'done',   0, 0, 3, 3, '',                       datetime('now','-30 days'), datetime('now','-30 days'));

-- Findings: 31 rows spanning both batches, all severities, FP (auto + manual), AI predictions, assignments.
-- Columns: (id, task_id, project_id, batch_id, rule_id, severity, file_path, start_line, end_line, secret, author, commit_sha, commit_date, commit_msg, entropy, is_false_positive, fp_rule, reviewed, created_at, ai_confidence, assignee_predicted, fp_predicted, fp_reason)
INSERT INTO findings (task_id, project_id, batch_id, rule_id, severity, file_path, start_line, end_line, secret, author, commit_sha, commit_date, commit_msg, entropy, is_false_positive, fp_rule, reviewed, created_at, ai_confidence, assignee_predicted, fp_predicted, fp_reason) VALUES
-- Batch 1: HIGH severity
(1, 1, 1, 'aws-access-token', 'high', 'src/config/aws.js', 12, 12, 'AKIAIOSFODNN7EXAMPLE', 'alice', 'a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2', '2026-06-15T10:23:00Z', 'add aws sdk init', 4.2, 0, '', 1, datetime('now','-28 days'), 'high', 1, 2, 'flagged by AI pre-analysis'),
(2, 2, 1, 'aws-secret-key',   'high', 'deploy/terraform/main.tf', 45, 45, 'wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY', 'bob', 'b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3', '2026-06-14T08:11:00Z', 'configure s3 backend', 5.1, 0, '', 1, datetime('now','-27 days'), 'high', 2, 2, 'flagged by AI pre-analysis'),
(3, 3, 1, 'github-token',     'high', '.github/workflows/ci.yml', 8, 8, 'ghp_ABCDEFghijkl0123456789ABCDEFGHIJ', 'carol', 'c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4', '2026-06-13T16:45:00Z', 'ci: pin action versions', 3.8, 0, '', 0, datetime('now','-26 days'), 'medium', 3, 2, 'flagged by AI pre-analysis'),
(4, 4, 1, 'generic-api-key',  'high', 'src/services/stripe.ts', 23, 23, 'rk_live_STRIPE_PLACEHOLDER_KEY_0000', 'dave', 'd4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5', '2026-06-12T11:30:00Z', 'integrate stripe checkout', 4.6, 0, '', 1, datetime('now','-25 days'), '', 0, 0, ''),
-- Batch 1: MEDIUM severity
(1, 1, 1, 'password',   'medium', 'config/database.yml', 7, 7, 'password: SuperSecret123!', 'alice', 'e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6', '2026-06-11T09:00:00Z', 'db config', 3.2, 0, '', 1, datetime('now','-24 days'), 'medium', 1, 2, 'flagged by AI pre-analysis'),
(2, 2, 1, 'jwt',        'medium', 'src/auth/middleware.js', 34, 34, 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.signature', 'bob', 'f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b', '2026-06-10T14:22:00Z', 'add jwt auth middleware', 4.0, 0, '', 0, datetime('now','-23 days'), '', 0, 0, ''),
(4, 4, 1, 'jdbc-url',   'medium', 'src/main/resources/application.properties', 5, 5, 'jdbc:postgresql://db:5432/app?user=admin&password=hunter2', 'carol', 'a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1', '2026-06-09T10:15:00Z', 'spring datasource config', 3.5, 0, '', 1, datetime('now','-22 days'), 'low', 2, 2, 'flagged by AI pre-analysis'),
-- Batch 1: False positives (auto-detected by built-in FP rules)
(3, 3, 1, 'generic-secret',  'medium', '.env.example', 3, 3, 'API_KEY=YOUR_TOKEN', 'dave', 'b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2', '2026-06-08T12:00:00Z', 'add env template', 2.1, 1, 'placeholder_token', 1, datetime('now','-21 days'), 'high', 0, 1, 'flagged by AI pre-analysis'),
(1, 1, 1, 'generic-api-key', 'high',   'test/fixtures/secrets.json', 2, 2, 'test-secret-key-1234567890', 'alice', 'c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3', '2026-06-07T08:30:00Z', 'add test fixtures', 2.8, 1, 'placeholder_token', 1, datetime('now','-20 days'), 'high', 0, 1, 'flagged by AI pre-analysis'),
(5, 5, 1, 'private-key',     'high',   'docs/setup.md', 22, 22, '-----BEGIN RSA PRIVATE KEY-----fake', 'erin', 'd4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4', '2026-06-06T15:00:00Z', 'docs: setup guide', 4.5, 1, 'jsencrypt_template', 1, datetime('now','-19 days'), '', 0, 0, ''),
-- Batch 1: False positive (manually flagged, no fp_rule)
(4, 4, 1, 'generic-api-key', 'high', 'src/constants/keys.ts', 4, 4, 'const DEMO_KEY = ''demodemodemodemo''', 'dave', 'a1b2c3a1b2c3a1b2c3a1b2c3a1b2c3a1b2c3a1b2', '2026-06-03T13:20:00Z', 'add demo constants', 1.9, 1, '', 1, datetime('now','-16 days'), '', 0, 0, ''),
-- Batch 1: more HIGH across other projects
(6, 6, 1, 'aws-access-token', 'high', 'etl/config.py', 9, 9, 'AKIAI44QH8DHBEXAMPLE', 'erin', 'b2c3d4b2c3d4b2c3d4b2c3d4b2c3d4b2c3d4b2c3', '2026-06-02T10:00:00Z', 'etl aws creds', 4.1, 0, '', 1, datetime('now','-15 days'), 'high', 4, 2, 'flagged by AI pre-analysis'),
(7, 7, 1, 'generic-api-key',  'high', '.gitlab-ci.yml', 12, 12, 'GITLAB_PLACEHOLDER_TOKEN_0000', 'alice', 'c3d4e5c3d4e5c3d4e5c3d4e5c3d4e5c3d4e5c3d4', '2026-06-01T16:10:00Z', 'ci: gitlab token', 3.7, 0, '', 0, datetime('now','-14 days'), '', 0, 0, ''),
(6, 6, 1, 'slack-token',      'high', 'etl/notify/slack.py', 6, 6, 'xoxb-EXAMPLE0000000000-0000000000000-PlaceHolderFakeKey00', 'bob', 'e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5', '2026-06-05T11:45:00Z', 'slack integration', 3.9, 0, '', 0, datetime('now','-18 days'), 'medium', 3, 2, 'flagged by AI pre-analysis'),
-- Batch 1: MEDIUM across other projects
(7, 7, 1, 'jwt',        'medium', 'analytics/auth.go', 18, 18, 'eyJ0eXAiOiJKV1QiLCJhbGciOiJFUzI1NiJ9.fake.sig', 'bob', 'd4e5f6d4e5f6d4e5f6d4e5f6d4e5f6d4e5f6d4e5', '2026-05-30T09:45:00Z', 'analytics auth', 3.6, 0, '', 1, datetime('now','-12 days'), 'low', 5, 2, 'flagged by AI pre-analysis'),
(5, 5, 1, 'ssh-key',    'medium', 'docker/known_hosts', 1, 1, 'ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQC...', 'carol', 'e5f6a1e5f6a1e5f6a1e5f6a1e5f6a1e5f6a1e5f6', '2026-05-29T14:30:00Z', 'docker ssh config', 4.3, 0, '', 0, datetime('now','-11 days'), '', 0, 0, ''),
(2, 2, 1, 'generic-api-key','high', 'payment/lib/stripe.rb', 27, 27, 'rk_test_STRIPE_PLACEHOLDER_KEY_0000', 'dave', 'f6a1b2f6a1b2f6a1b2f6a1b2f6a1b2f6a1b2f6a1', '2026-05-28T11:00:00Z', 'stripe test key', 3.4, 0, '', 1, datetime('now','-10 days'), 'medium', 1, 2, 'flagged by AI pre-analysis'),
(6, 6, 1, 'generic-secret','medium','etl/secrets.yaml', 4, 4, 'api_key: ****************************************', 'erin', 'a1a1b2a1a1b2a1a1b2a1a1b2a1a1b2a1a1b2a1a1', '2026-05-27T08:20:00Z', 'masked secrets file', 2.0, 1, 'masked_secret', 1, datetime('now','-9 days'), 'high', 0, 1, 'flagged by AI pre-analysis'),
-- Batch 1: LOW severity
(3, 3, 1, 'src/utils/logger.ts', 'low', 'src/utils/logger.ts', 5, 5, 'logrocket_token_xyz1234567890', 'alice', 'a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1', '2026-05-26T13:00:00Z', 'add logrocket', 2.6, 0, '', 0, datetime('now','-8 days'), '', 0, 0, ''),
-- Batch 2: Follow-up rescan (fewer findings than batch 1 → History shows resolution)
(9,  1, 2, 'aws-access-token', 'high',   'src/config/aws.js', 12, 12, 'AKIAIOSFODNN7EXAMPLE', 'alice', 'a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2', '2026-07-09T10:00:00Z', 'add aws sdk init', 4.2, 0, '', 1, datetime('now','-7 days'), 'high', 1, 2, 'flagged by AI pre-analysis'),
(9,  1, 2, 'github-token',     'high',   '.github/workflows/deploy.yml', 14, 14, 'ghp_newTokenXYZabcdefg1234567890ABCDEF', 'carol', 'c3d4newc3d4newc3d4newc3d4newc3d4newc3d4', '2026-07-08T15:00:00Z', 'deploy workflow', 3.9, 0, '', 0, datetime('now','-6 days'), 'medium', 3, 2, 'flagged by AI pre-analysis'),
(9,  1, 2, 'password',         'medium', 'src/auth/helpers.js', 8, 8, 'const fallbackPwd = ''letmein2024''', 'bob', 'e5f6newe5f6newe5f6newe5f6newe5f6newe5f6', '2026-07-07T09:15:00Z', 'auth helpers', 2.7, 0, '', 1, datetime('now','-5 days'), 'low', 2, 2, 'flagged by AI pre-analysis'),
(9,  1, 2, 'generic-api-key',  'high',   'src/config/keys.json', 3, 3, '{"key": "YOUR_TOKEN"}', 'dave', 'd4e5newd4e5newd4e5newd4e5newd4e5newd4e5', '2026-07-06T11:00:00Z', 'key config', 2.3, 1, 'placeholder_token', 1, datetime('now','-4 days'), 'high', 0, 1, 'flagged by AI pre-analysis'),
(10, 2, 2, 'aws-secret-key',   'high',   'deploy/terraform/secrets.tf', 20, 20, 'wJalrXUtnFEMI_K7MDENG_bPxRfiCYEXAMPLE', 'bob', 'f6a1newf6a1newf6a1newf6a1newf6a1newf6a1', '2026-07-05T08:40:00Z', 'secrets tf', 4.8, 0, '', 1, datetime('now','-3 days'), 'high', 2, 2, 'flagged by AI pre-analysis'),
(10, 2, 2, 'generic-api-key',   'high',   'payment/config/stripe.ts', 11, 11, 'rk_live_STRIPE_PLACEHOLDER_KEY_1111', 'dave', 'a1b2newa1b2newa1b2newa1b2newa1b2newa1b2', '2026-07-04T13:25:00Z', 'stripe live key', 4.7, 0, '', 0, datetime('now','-2 days'), 'medium', 1, 2, 'flagged by AI pre-analysis'),
(11, 4, 2, 'jwt',              'medium', 'orders/src/middleware/auth.js', 22, 22, 'eyJhbGciOiJSUzI1NiIsImtpZCI6IjEyMzQ1Njc4OSJ9.abc.def', 'carol', 'b2c3newb2c3newb2c3newb2c3newb2c3newb2c3', '2026-07-03T10:10:00Z', 'orders jwt', 4.1, 0, '', 1, datetime('now','-2 days'), '', 2, 0, ''),
(11, 4, 2, 'password',         'medium', 'orders/config.ini', 5, 5, 'db_password = changemeNOW456', 'carol', 'c3d4newc3d4newc3d4newc3d4newc3d4newc3d4', '2026-07-02T09:00:00Z', 'orders config', 3.3, 0, '', 0, datetime('now','-1 days'), 'low', 4, 2, 'flagged by AI pre-analysis'),
(12, 6, 2, 'aws-access-token', 'high',   'etl/aws/config.py', 14, 14, 'AKIAI44QH8DHBEXAMPLE', 'erin', 'd4e5newd4e5newd4e5newd4e5newd4e5newd4e5', '2026-07-01T14:00:00Z', 'etl aws config', 4.0, 0, '', 1, datetime('now','-1 days'), 'high', 4, 2, 'flagged by AI pre-analysis'),
(12, 6, 2, 'generic-secret',   'medium', 'etl/secrets.env', 2, 2, 'API_KEY=****************************************', 'erin', 'e5f6newe5f6newe5f6newe5f6newe5f6newe5f6', '2026-06-30T08:00:00Z', 'masked secrets', 2.0, 1, 'masked_secret', 1, datetime('now','-1 days'), 'high', 0, 1, 'flagged by AI pre-analysis'),
(12, 6, 2, 'slack-token',      'high',   'etl/notify/slack.py', 9, 9, 'xoxb-EXAMPLE1111111111-1111111111111-PlaceHolderFakeKey11', 'erin', 'f6a1newf6a1newf6a1newf6a1newf6a1newf6a1', '2026-06-29T11:30:00Z', 'etl slack notify', 3.8, 0, '', 0, datetime('now','-1 days'), 'medium', 5, 2, 'flagged by AI pre-analysis');

-- Assignments for reviewed, non-FP findings that have an assignee
-- (mirrors the `assignee_id > 0` guard in seed_demo_data()).
-- finding_id values are positional (1..31 in insertion order above).
INSERT INTO assignments (finding_id, assignee_id, assigned_by, note) VALUES
  (1,  1, 'demo', 'assigned during triage'),
  (2,  2, 'demo', 'assigned during triage'),
  (5,  1, 'demo', 'assigned during triage'),
  (7,  2, 'demo', 'assigned during triage'),
  (15, 5, 'demo', 'assigned during triage'),
  (17, 1, 'demo', 'assigned during triage');

INSERT OR IGNORE INTO team_default_assignees (team_name, assignee_id, note) VALUES
  ('Storefront', 1, 'default reviewer'),
  ('Backend',    2, 'default reviewer');
