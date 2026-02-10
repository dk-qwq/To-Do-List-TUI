#![allow(warnings)]
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::task::{Task, Folder, Node};
use chrono::{DateTime, Utc};

#[derive(Debug, Serialize, Deserialize)]
pub struct AppState {
    pub root: Folder,
}

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path;

fn save_state(path: String, state: &AppState) -> anyhow::Result<()> {
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    serde_json::to_writer_pretty(writer, state)?;
    Ok(())
}

pub fn load_state_from_file(path: String) -> anyhow::Result<AppState> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let state = serde_json::from_reader(reader)?;
    Ok(state)
}

impl AppState {
    pub fn new() -> Self {
        Self {
            root: Folder::new("Root".to_string()),
        }
    }

    pub fn save_state(&self) -> anyhow::Result<()> {
        let path = crate::config::get_state_file_path();
        save_state(path, self)?;
        Ok(())
    }

    pub fn load_state() -> AppState {
        let path = crate::config::get_state_file_path();
        load_state_from_file(path).unwrap_or_else(|_| AppState::new())
    }
}

mod tests_storage {
    use super::*;

    #[test]
    fn test_save_and_load_state() {
        let temp_path = "test_state.json".to_string();

        let mut root = Folder::new("Root".to_string());
        let task = Task::new("Test Task".to_string());
        root.add_child(Node::Task(task));

        let state = AppState { root };

        save_state(temp_path.clone(), &state).unwrap();
        let loaded_state = load_state_from_file(temp_path.clone()).unwrap();

        assert_eq!(loaded_state.root.name(), "Root");
        assert_eq!(loaded_state.root.all().len(), 1);

        std::fs::remove_file(temp_path).unwrap();
    }
}