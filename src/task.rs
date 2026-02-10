#![allow(warnings)]

use uuid::Uuid;
use chrono::{DateTime, Local, Utc};
use crate::config::get_time_format;

#[derive(Debug)]
pub enum TodoError {
    TaskNotFound,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct Task {
    id: Uuid,
    pub content: String,
    completed: bool,
    created_at: DateTime<Utc>,
}

impl Task {
    pub fn new(content: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            content,
            completed: false,
            created_at: Utc::now(),
        }
    }

    pub fn mark_completed(&mut self) {
        self.completed = true;
    }

    pub fn mark_uncompleted(&mut self) {
        self.completed = false;
    }

    pub fn toggle_completed(&mut self) {
        self.completed = !self.completed;
    }

    pub fn content(&self) -> &str{
        &self.content
    }

    pub fn created_at(&self) -> String {
        let fmt = get_time_format();
        self.created_at
            .with_timezone(&Local)
            .format(&fmt)
            .to_string()
    }

    pub fn is_completed(&self) -> bool {
        self.completed
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Clone)]
pub enum Node {
    Task(Task),
    Folder(Folder),
}

impl Node {
    pub fn is_task(&self) -> bool {
        matches!(self, Node::Task(_))
    }

    pub fn is_folder(&self) -> bool {
        matches!(self, Node::Folder(_))
    }

    pub fn as_task(&self) -> Option<&Task> {
        match self {
            Node::Task(task) => Some(task),
            _ => None,
        }
    }

    pub fn as_task_mut(&mut self) -> Option<&mut Task> {
        match self {
            Node::Task(task) => Some(task),
            _ => None,
        }
    }

    pub fn as_folder(&self) -> Option<&Folder> {
        match self {
            Node::Folder(folder) => Some(folder),
            _ => None,
        }
    }

    pub fn as_folder_mut(&mut self) -> Option<&mut Folder> {
        match self {
            Node::Folder(folder) => Some(folder),
            _ => None,
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Clone)]
pub struct Folder {
    id: Uuid,
    pub name: String,
    children: Vec<Node>,
    created_at: DateTime<Utc>,
}

impl Folder {
    pub fn new(name: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            children: Vec::new(),
            created_at: Utc::now(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn created_at(&self) -> String {
        let fmt = get_time_format();
        self.created_at
            .with_timezone(&Local)
            .format(&fmt)
            .to_string()
    }

    pub fn add_child(&mut self, child: Node) {
        self.children.push(child);
    }

    pub fn remove_child(&mut self, id: Uuid) -> Result<(), TodoError> {
        if let Some(pos) = self.children.iter().position(|child| match child {
            Node::Task(task) => task.id == id,
            Node::Folder(folder) => folder.id == id,
        }) {
            self.children.remove(pos);
            Ok(())
        } else {
            Err(TodoError::TaskNotFound)
        }
    }

    pub fn all(&self) -> &Vec<Node> {
        &self.children
    }

    pub fn children_mut(&mut self) -> &mut Vec<Node> {
        &mut self.children
    }

    pub fn get_child(&self, index: usize) -> Option<&Node> {
        self.children.get(index)
    }

    pub fn get_child_mut(&mut self, index: usize) -> Option<&mut Node> {
        self.children.get_mut(index)
    }

    pub fn remove_child_at(&mut self, index: usize) -> Option<Node> {
        if index < self.children.len() {
            Some(self.children.remove(index))
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        self.children.len()
    }

    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }
}

#[cfg(test)]
mod tests_task {
    use super::*;

    #[test]
    fn test_task_creation() {
        let content = String::from("Test task");
        let task = Task::new(content.clone());

        assert_eq!(task.content(), content);
        assert!(!task.is_completed());
    }

    #[test]
    fn test_mark_completed() {
        let mut task = Task::new(String::from("Test task"));
        task.mark_completed();
        assert!(task.is_completed());
    }

    #[test]
    fn test_mark_uncompleted() {
        let mut task = Task::new(String::from("Test task"));
        task.mark_completed();
        task.mark_uncompleted();
        assert!(!task.is_completed());
    }
}

mod tests_folder {
    use super::*;

    #[test]
    fn test_folder_creation() {
        let name = String::from("Test folder");
        let folder = Folder::new(name.clone());

        assert_eq!(folder.name(), name);
        assert!(folder.all().is_empty());
    }

    #[test]
    fn test_add_and_remove_child() {
        let mut folder = Folder::new(String::from("Test folder"));
        let task = Task::new(String::from("Test task"));
        let task_id = task.id;
        folder.add_child(Node::Task(task));

        assert_eq!(folder.all().len(), 1);

        folder.remove_child(task_id).unwrap();
        assert!(folder.all().is_empty());
    }

    #[test]
    fn test_remove_nonexistent_child() {
        let mut folder = Folder::new(String::from("Test folder"));
        let fake_id = Uuid::new_v4();

        let result = folder.remove_child(fake_id);
        assert!(matches!(result, Err(TodoError::TaskNotFound)));
    }
}