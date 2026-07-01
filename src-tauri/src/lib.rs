mod commands;
mod config;
mod db;
mod scanner;

use db::Database;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub struct AppState {
    pub db: Arc<Database>,
    pub scan_cancel: Arc<AtomicBool>,
}

pub fn run() {
    let home = config::app_home();
    let _ = std::fs::create_dir_all(&home);
    let _ = std::fs::create_dir_all(format!("{}/workspace", home));
    let _ = std::fs::create_dir_all(format!("{}/reports", home));

    let new_db = format!("{}/scanner_app.db", home);
    let old_db = "/works/scan_workspace/scanner_app.db";
    if !std::path::Path::new(&new_db).exists() && std::path::Path::new(old_db).exists() {
        let _ = std::fs::copy(old_db, &new_db);
    }
    let new_env = format!("{}/.env", home);
    let old_env = "/works/scan_workspace/.env";
    if !std::path::Path::new(&new_env).exists() {
        if std::path::Path::new(old_env).exists() {
            let _ = std::fs::copy(old_env, &new_env);
        } else {
            let _ = std::fs::write(&new_env, "# GitLab 凭据\n# GITLAB_USER=your_user\n# GITLAB_TOKEN=your_token\n");
        }
    }

    let cfg = config::AppConfig::default();
    let db = Database::new(&cfg.db_path).expect("Failed to open database");
    db.seed_team_members().expect("Failed to seed team members");

    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .manage(AppState {
            db: Arc::new(db),
            scan_cancel: Arc::new(AtomicBool::new(false)),
        })
        .invoke_handler(tauri::generate_handler![
            // Projects
            commands::get_projects, commands::add_project, commands::import_projects_csv,
            commands::import_projects_db, commands::toggle_project, commands::update_project_team,
            // Scan
            commands::start_scan, commands::cancel_scan, commands::get_scan_batches,
            commands::get_batch_tasks, commands::retry_scan_batch,
            // Findings
            commands::get_findings, commands::get_rule_options, commands::batch_mark_fp,
            commands::batch_mark_confirmed, commands::update_finding_status, commands::update_finding_team,
            // FP Rules
            commands::get_fp_rules, commands::add_fp_rule, commands::delete_fp_rule,
            commands::toggle_fp_rule, commands::test_fp_rule, commands::reapply_fp_rules,
            // Dashboard & History
            commands::get_dashboard_stats, commands::get_leak_trend,
            commands::get_history_comparison, commands::get_history_drilldown,
            // Settings
            commands::check_environment, commands::get_settings, commands::save_settings,
            commands::load_env_file, commands::save_env_var, commands::delete_env_var,
            // Team Members
            commands::get_all_teams, commands::get_team_by_author, commands::cleanup_no_author,
            // Assignments
            commands::list_team_members_with_email, commands::assign_finding_cmd,
            commands::batch_assign_findings_cmd, commands::unassign_finding_cmd,
            commands::get_assignment_cmd, commands::export_assignments_xlsx,
            // Team Default Assignees
            commands::list_team_defaults, commands::get_team_default,
            commands::upsert_team_default, commands::delete_team_default,
            commands::batch_auto_assign,
            // AI Analysis
            commands::analyze_findings_batch, commands::analyze_single_finding,
            commands::test_ai_connection,
            // Reports
            commands::generate_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
