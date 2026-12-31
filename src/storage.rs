#![allow(warnings)]
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::task::{Task, Folder, Node};
use chrono::{DateTime, Utc};

#[derive(Debug, Serialize, Deserialize)]
pub struct AppState {
    pub root: Folder,
}

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::Path;
use anyhow::Context;

fn save_state(path: String, state: &AppState) -> anyhow::Result<()> {
    save_with(Path::new(&path), state, |tmp, dest| fs::rename(tmp, dest))
        .with_context(|| format!("write {path}"))
}

fn save_with(
    dest: &Path,
    state: &AppState,
    replace: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> anyhow::Result<()> {
    match fs::symlink_metadata(dest) {
        Ok(meta) => {
            anyhow::ensure!(meta.is_file(), "expected a regular save file");
            // Rename alone would bypass a read-only file in a writable directory.
            OpenOptions::new().write(true).open(dest)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let tmp = dest.with_file_name(format!(".tasks-{}.tmp", Uuid::new_v4()));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts.open(&tmp)?;
    let result = (|| -> anyhow::Result<()> {
        let mut writer = BufWriter::new(file);
        serde_json::to_writer_pretty(&mut writer, state)?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);
        replace(&tmp, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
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

    pub fn load_state() -> anyhow::Result<AppState> {
        let path = crate::config::get_state_file_path();
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(AppState::new()),
            Err(e) => Err(e).with_context(|| format!("read {path}")),
            Ok(meta) => {
                anyhow::ensure!(meta.is_file(), "{path} is not a regular file");
                load_state_from_file(path.clone()).with_context(|| format!("read {path}"))
            }
        }
    }
}

mod tests_storage {
    use super::*;

    #[test]
    fn failed_replacement_retains_original() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir(&root).unwrap();
        let target = root.join("tasks.json");
        fs::write(&target, b"original").unwrap();
        let mut attempted = false;
        let result = save_with(&target, &AppState::new(), |tmp, dest| {
            assert_eq!(dest, target);
            assert_eq!(tmp.parent(), target.parent());
            assert!(serde_json::from_reader::<_, AppState>(File::open(tmp)?).is_ok());
            attempted = true;
            // Exercise a real rename failure with a directory as destination.
            fs::rename(tmp, &root)
        });
        assert!(attempted && result.is_err());
        assert_eq!(fs::read(&target).unwrap(), b"original");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_file(target).unwrap();
        fs::remove_dir(root).unwrap();
    }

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