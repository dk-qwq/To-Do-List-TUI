#![allow(warnings)]

use once_cell::sync::Lazy;
use std::sync::RwLock;

static TIME_FORMAT: Lazy<RwLock<Option<String>>> = 
    Lazy::new(|| RwLock::new(None));

const DEFAULT_TIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

pub fn set_time_format(fmt: impl Into<String>) {
    let mut guard = TIME_FORMAT.write().unwrap();
    *guard = Some(fmt.into())
}

pub fn get_time_format() -> String {
    let guard = TIME_FORMAT.read().unwrap();
    guard
        .as_deref()
        .unwrap_or(DEFAULT_TIME_FORMAT)
        .to_string()
}

static APP_STATE_FILE: Lazy<RwLock<Option<String>>> = 
    Lazy::new(|| RwLock::new(None));

const DEFAULT_STATE_FILE: &str = "tasks.json";

pub fn set_state_file_path(path: impl Into<String>) {
    let mut guard = APP_STATE_FILE.write().unwrap();
    *guard = Some(path.into())
}

pub fn get_state_file_path() -> String {
    let guard = APP_STATE_FILE.read().unwrap();
    guard
        .as_deref()
        .unwrap_or(DEFAULT_STATE_FILE)
        .to_string()
}

mod tests_config {
    use super::*;

    #[test]
    fn test_time_format() {
        // Default format
        assert_eq!(get_time_format(), DEFAULT_TIME_FORMAT);

        // Set custom format
        let custom_format = "%d/%m/%Y %I:%M %p";
        set_time_format(custom_format);
        assert_eq!(get_time_format(), custom_format.to_string());
    }

    #[test]
    fn test_state_file_path() {
        // Default path
        assert_eq!(get_state_file_path(), DEFAULT_STATE_FILE);

        // Set custom path
        let custom_path = "my_tasks.json";
        set_state_file_path(custom_path);
        assert_eq!(get_state_file_path(), custom_path.to_string());
    }
}