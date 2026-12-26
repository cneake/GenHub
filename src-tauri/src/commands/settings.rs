// Settings & Config Import/Export commands
use crate::db::Database;
use serde_json;
use std::panic::catch_unwind;

// ===== Settings =====
#[tauri::command]
pub fn get_setting(key: String, db: tauri::State<'_, Database>) -> Result<Option<String>, String> {
    db.get_setting(&key)
}
#[tauri::command]
pub fn set_setting(key: String, value: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    db.set_setting(&key, &value)
}


// ===== Config Import/Export =====
#[tauri::command]
pub fn export_all_configs(db: tauri::State<'_, Database>) -> Result<String, String> {
    let json: serde_json::Value = db.export_all()?;
    serde_json::to_string_pretty(&json).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn import_all_configs(data: serde_json::Value, merge: bool, db: tauri::State<'_, Database>) -> Result<serde_json::Value, String> {
    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        db.import_all(&data, merge)
    }));
    match result {
        Ok(import_result) => import_result,
        Err(panic_err) => {
            let msg = if let Some(s) = panic_err.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = panic_err.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "未知panic".to_string()
            };
            Err(format!("导入时panic: {}", msg))
        }
    }
}

