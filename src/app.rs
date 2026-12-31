use crate::task::{Task, Folder, Node};
use crate::storage::AppState;

/// 应用模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    InsertTask,
    InsertFolder,
}

/// 应用状态
pub struct App {
    pub state: AppState,
    pub folder_path: Vec<usize>,  // 当前文件夹路径（索引栈）
    pub selected_index: usize,
    pub scroll_offset: usize,
    pub mode: Mode,
    pub input_buffer: String,
    pub should_quit: bool,
    pub save_error: Option<String>,
}

impl App {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            state: AppState::load_state()?,
            folder_path: Vec::new(),  // 从根文件夹开始
            selected_index: 0,
            scroll_offset: 0,
            mode: Mode::Normal,
            input_buffer: String::new(),
            should_quit: false,
            save_error: None,
        })
    }

    /// 获取当前文件夹的可变引用（使用 unsafe 代码绕过借用检查）
    pub fn current_folder_mut(&mut self) -> &mut Folder {
        let mut current: *mut Folder = &mut self.state.root;
        
        for &idx in &self.folder_path {
            unsafe {
                if let Some(Node::Folder(f)) = (*current).get_child_mut(idx) {
                    current = f as *mut Folder;
                } else {
                    break;
                }
            }
        }
        
        unsafe { &mut *current }
    }

    /// 获取当前文件夹的引用
    pub fn current_folder(&self) -> &Folder {
        let mut folder = &self.state.root;
        for &idx in &self.folder_path {
            if let Some(Node::Folder(f)) = folder.get_child(idx) {
                folder = f;
            }
        }
        folder
    }

    /// 获取当前路径字符串
    pub fn current_path(&self) -> String {
        if self.folder_path.is_empty() {
            return "/".to_string();
        }
        
        let mut path = String::from("/");
        let mut folder = &self.state.root;
        
        for &idx in &self.folder_path {
            if let Some(Node::Folder(f)) = folder.get_child(idx) {
                path.push_str(&f.name);
                path.push('/');
                folder = f;
            }
        }
        
        path
    }

    /// 向下移动选中指针
    pub fn move_down(&mut self) {
        let folder = self.current_folder();
        if !folder.is_empty() && self.selected_index < folder.len() - 1 {
            self.selected_index += 1;
        }
    }

    /// 向上移动选中指针
    pub fn move_up(&mut self) {
        if self.selected_index > 0 {
            self.selected_index -= 1;
        }
    }

    /// 跳转到列表顶部
    pub fn jump_to_top(&mut self) {
        self.selected_index = 0;
    }

    /// 跳转到列表底部
    pub fn jump_to_bottom(&mut self) {
        let folder = self.current_folder();
        if !folder.is_empty() {
            self.selected_index = folder.len() - 1;
        }
    }

    /// 进入文件夹
    pub fn enter_folder(&mut self) {
        let folder = self.current_folder();
        if let Some(node) = folder.get_child(self.selected_index) {
            if node.is_folder() {
                self.folder_path.push(self.selected_index);
                self.selected_index = 0;
                self.scroll_offset = 0;
            }
        }
    }

    /// 返回上一级文件夹
    pub fn go_back(&mut self) {
        if !self.folder_path.is_empty() {
            self.folder_path.pop();
            self.selected_index = 0;
            self.scroll_offset = 0;
        }
    }

    /// 切换当前项的完成状态（仅对任务有效）
    pub fn toggle_current_task(&mut self) {
        let selected = self.selected_index;
        let folder = self.current_folder_mut();
        if let Some(node) = folder.get_child_mut(selected) {
            if let Some(task) = node.as_task_mut() {
                task.toggle_completed();
                self.save_state();
            }
        }
    }

    /// 删除当前选中的项
    pub fn delete_current_item(&mut self) {
        let selected = self.selected_index;
        let folder = self.current_folder_mut();
        if !folder.is_empty() {
            folder.remove_child_at(selected);
            // 调整选中索引，防止越界
            let new_len = folder.len();
            if self.selected_index >= new_len && self.selected_index > 0 {
                self.selected_index -= 1;
            }
            self.save_state();
        }
    }

    /// 添加新任务
    pub fn add_task(&mut self, content: String) {
        if !content.trim().is_empty() {
            let task = Task::new(content);
            let folder = self.current_folder_mut();
            folder.add_child(Node::Task(task));
            self.save_state();
        }
    }

    /// 添加新文件夹
    pub fn add_folder(&mut self, name: String) {
        if !name.trim().is_empty() {
            let folder = Folder::new(name);
            let current = self.current_folder_mut();
            current.add_child(Node::Folder(folder));
            self.save_state();
        }
    }

    /// 计算当前文件夹中已完成任务数量
    pub fn completed_count(&self) -> usize {
        self.current_folder()
            .all()
            .iter()
            .filter(|node| {
                if let Some(task) = node.as_task() {
                    task.is_completed()
                } else {
                    false
                }
            })
            .count()
    }

    /// 计算当前文件夹中任务总数
    pub fn task_count(&self) -> usize {
        self.current_folder()
            .all()
            .iter()
            .filter(|node| node.is_task())
            .count()
    }

    /// 调整滚动偏移，确保选中项在可视区域内
    pub fn adjust_scroll(&mut self, list_height: usize) {
        if list_height == 0 {
            return;
        }

        // 如果选中项在可视区域上方
        if self.selected_index < self.scroll_offset {
            self.scroll_offset = self.selected_index;
        }

        // 如果选中项在可视区域下方
        if self.selected_index >= self.scroll_offset + list_height {
            self.scroll_offset = self.selected_index - list_height + 1;
        }
    }

    /// 保存状态到文件
    pub fn save_state(&mut self) {
        self.save_error = self.state.save_state().err().map(|err| format!("{err:#}"));
    }

    fn request_quit(&mut self) {
        if self.save_error.is_some() {
            self.save_state();
        }
        self.should_quit = self.save_error.is_none();
    }
}

/// 处理普通模式下的键盘事件
pub fn handle_normal_mode(app: &mut App, key: crossterm::event::KeyEvent) {
    use crossterm::event::{KeyCode, KeyModifiers};
    
    match key.code {
        KeyCode::Char('q') => app.request_quit(),
        KeyCode::Char('r') if app.save_error.is_some() => app.save_state(),
        KeyCode::Char('Q') if app.save_error.is_some() => app.should_quit = true,
        KeyCode::Char('j') => app.move_up(),
        KeyCode::Char('k') => app.move_down(),
        KeyCode::Char('g') => app.jump_to_top(),
        KeyCode::Char('G') => app.jump_to_bottom(),
        KeyCode::Char('x') => app.toggle_current_task(),
        KeyCode::Char('d') => app.delete_current_item(),
        KeyCode::Char('i') => {
            app.mode = Mode::InsertTask;
            app.input_buffer.clear();
        }
        KeyCode::Char('a') => {
            app.mode = Mode::InsertFolder;
            app.input_buffer.clear();
        }
        KeyCode::Char('l') | KeyCode::Enter => app.enter_folder(),
        KeyCode::Char('h') | KeyCode::Backspace => app.go_back(),
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.request_quit();
        }
        _ => {}
    }
}

/// 处理新增任务模式下的键盘事件
pub fn handle_insert_task_mode(app: &mut App, key: crossterm::event::KeyEvent) {
    use crossterm::event::KeyCode;
    
    match key.code {
        KeyCode::Enter => {
            app.add_task(app.input_buffer.clone());
            app.input_buffer.clear();
            app.mode = Mode::Normal;
        }
        KeyCode::Esc => {
            app.input_buffer.clear();
            app.mode = Mode::Normal;
        }
        KeyCode::Char(c) => {
            app.input_buffer.push(c);
        }
        KeyCode::Backspace => {
            app.input_buffer.pop();
        }
        _ => {}
    }
}

/// 处理新增文件夹模式下的键盘事件
pub fn handle_insert_folder_mode(app: &mut App, key: crossterm::event::KeyEvent) {
    use crossterm::event::KeyCode;
    
    match key.code {
        KeyCode::Enter => {
            app.add_folder(app.input_buffer.clone());
            app.input_buffer.clear();
            app.mode = Mode::Normal;
        }
        KeyCode::Esc => {
            app.input_buffer.clear();
            app.mode = Mode::Normal;
        }
        KeyCode::Char(c) => {
            app.input_buffer.push(c);
        }
        KeyCode::Backspace => {
            app.input_buffer.pop();
        }
        _ => {}
    }
}
