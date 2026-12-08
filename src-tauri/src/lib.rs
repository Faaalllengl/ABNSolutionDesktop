use tauri::Manager;

pub mod app_state;
pub mod commands;
pub mod db_migrations;
pub mod document_models;
pub mod documents_docx;
pub mod documents_xlsx;
pub mod error;
pub mod files;
pub mod formatting;
pub mod models;
pub mod pdf_import;
pub mod services;
pub mod translation;
pub mod validation;
pub mod xlsx_import;

pub use error::{AppError, ErrorCode, Result};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(data_dir.join("orders"))?;
            std::fs::create_dir_all(data_dir.join("BaseUpdate"))?;
            std::fs::create_dir_all(data_dir.join("backups"))?;
            std::fs::create_dir_all(data_dir.join("logs"))?;
            let db_path = data_dir.join("abn_solution.db");
            let resource_dir = app.path().resource_dir()?;
            let conn = rusqlite::Connection::open(&db_path)?;
            conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
            let schema_version: i64 =
                conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
            if schema_version == 0 {
                conn.execute_batch(include_str!("../migrations/001_initial.sql"))?;
            }
            db_migrations::migrate_to_current(&conn)?;
            app.manage(app_state::AppState {
                db_path,
                data_dir,
                resource_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_get_status,
            commands::app_import_legacy_database,
            commands::clients_list,
            commands::orders_list,
            commands::order_get,
            commands::order_update,
            commands::order_delete,
            commands::order_item_delete,
            commands::order_set_identification_targets,
            commands::catalog_search,
            commands::catalog_update_part,
            commands::catalog_set_act_requirement,
            commands::acts_list,
            commands::act_get,
            commands::act_create,
            commands::act_delete,
            commands::act_add_part,
            commands::act_remove_part,
            commands::catalog_create_update_template,
            commands::catalog_import_update,
            commands::catalog_preview_tnved_import,
            commands::catalog_apply_tnved_import,
            commands::order_document_add,
            commands::order_generate_documents,
            commands::order_import_identification_targets,
            commands::act_import_xlsx,
            commands::order_import_pdf,
            commands::order_translate,
            commands::translation_settings_get,
            commands::translation_secret_set,
            commands::translation_secret_clear
        ])
        .run(tauri::generate_context!())
        .expect("Tauri runtime failed");
}

#[cfg(test)]
mod golden_tests;
