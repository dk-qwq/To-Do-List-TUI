mod task;
mod config;
mod storage;
mod app;

use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame, Terminal,
};
use std::io;
use task::{Task, Folder, Node};
use storage::AppState;

/// 应用模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    InsertTask,
    InsertFolder,
}

/// 应用状态
struct App {
    state: AppState,
    folder_path: Vec<usize>,  // 当前文件夹路径（索引栈）
    selected_index: usize,
    scroll_offset: usize,
    mode: Mode,
    input_buffer: String,
    should_quit: bool,
}

impl App {
    fn new() -> Self {
        // 尝试加载已保存的状态，如果失败则创建新的
        let state = AppState::load_state();
        
        Self {
            state,
            folder_path: Vec::new(),  // 从根文件夹开始
            selected_index: 0,
            scroll_offset: 0,
            mode: Mode::Normal,
            input_buffer: String::new(),
            should_quit: false,
        }
    }

    /// 获取当前文件夹的可变引用（使用 unsafe 代码绕过借用检查）
    fn current_folder_mut(&mut self) -> &mut Folder {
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
    fn current_folder(&self) -> &Folder {
        let mut folder = &self.state.root;
        for &idx in &self.folder_path {
            if let Some(Node::Folder(f)) = folder.get_child(idx) {
                folder = f;
            }
        }
        folder
    }

    /// 获取当前路径字符串
    fn current_path(&self) -> String {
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
    fn move_down(&mut self) {
        let folder = self.current_folder();
        if !folder.is_empty() && self.selected_index < folder.len() - 1 {
            self.selected_index += 1;
        }
    }

    /// 向上移动选中指针
    fn move_up(&mut self) {
        if self.selected_index > 0 {
            self.selected_index -= 1;
        }
    }

    /// 跳转到列表顶部
    fn jump_to_top(&mut self) {
        self.selected_index = 0;
    }

    /// 跳转到列表底部
    fn jump_to_bottom(&mut self) {
        let folder = self.current_folder();
        if !folder.is_empty() {
            self.selected_index = folder.len() - 1;
        }
    }

    /// 进入文件夹
    fn enter_folder(&mut self) {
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
    fn go_back(&mut self) {
        if !self.folder_path.is_empty() {
            self.folder_path.pop();
            self.selected_index = 0;
            self.scroll_offset = 0;
        }
    }

    /// 切换当前项的完成状态（仅对任务有效）
    fn toggle_current_task(&mut self) {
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
    fn delete_current_item(&mut self) {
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
    fn add_task(&mut self, content: String) {
        if !content.trim().is_empty() {
            let task = Task::new(content);
            let folder = self.current_folder_mut();
            folder.add_child(Node::Task(task));
            self.save_state();
        }
    }

    /// 添加新文件夹
    fn add_folder(&mut self, name: String) {
        if !name.trim().is_empty() {
            let folder = Folder::new(name);
            let current = self.current_folder_mut();
            current.add_child(Node::Folder(folder));
            self.save_state();
        }
    }

    /// 计算当前文件夹中已完成任务数量
    fn completed_count(&self) -> usize {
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
    fn task_count(&self) -> usize {
        self.current_folder()
            .all()
            .iter()
            .filter(|node| node.is_task())
            .count()
    }

    /// 调整滚动偏移，确保选中项在可视区域内
    fn adjust_scroll(&mut self, list_height: usize) {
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
    fn save_state(&self) {
        let _ = self.state.save_state();
    }
}

fn main() -> Result<(), io::Error> {
    // 设置终端
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // 创建应用状态
    let mut app = App::new();

    // 运行应用
    let res = run_app(&mut terminal, &mut app);

    // 恢复终端
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("Error: {:?}", err);
    }

    Ok(())
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> io::Result<()> {
    loop {
        terminal.draw(|f| ui(f, app))?;

        if app.should_quit {
            break;
        }

        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                handle_key_event(app, key);
            }
        }
    }

    Ok(())
}

fn handle_key_event(app: &mut App, key: KeyEvent) {
    match app.mode {
        Mode::Normal => handle_normal_mode(app, key),
        Mode::InsertTask => handle_insert_task_mode(app, key),
        Mode::InsertFolder => handle_insert_folder_mode(app, key),
    }
}

fn handle_normal_mode(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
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
            app.should_quit = true;
        }
        _ => {}
    }
}

fn handle_insert_task_mode(app: &mut App, key: KeyEvent) {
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

fn handle_insert_folder_mode(app: &mut App, key: KeyEvent) {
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

fn ui(f: &mut Frame, app: &mut App) {
    // 创建三段式布局
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),      // 标题栏
            Constraint::Min(0),          // 内容列表区域
            Constraint::Length(3),       // 底部提示栏
        ])
        .split(f.area());

    // 渲染标题栏
    render_header(f, app, chunks[0]);

    // 渲染内容列表
    render_item_list(f, app, chunks[1]);

    // 渲染底部提示栏
    render_footer(f, app, chunks[2]);
}

fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let task_total = app.task_count();
    let task_completed = app.completed_count();
    let path = app.current_path();
    
    let title = format!(
        "TODO LIST ({} / {} done) | Path: {}",
        task_completed, task_total, path
    );

    let header = Paragraph::new(title)
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .block(Block::default().borders(Borders::ALL));

    f.render_widget(header, area);
}

fn render_item_list(f: &mut Frame, app: &mut App, area: Rect) {
    let list_height = area.height.saturating_sub(2) as usize; // 减去边框
    app.adjust_scroll(list_height);

    let folder = app.current_folder();
    let items: Vec<ListItem> = folder
        .all()
        .iter()
        .enumerate()
        .skip(app.scroll_offset)
        .take(list_height)
        .map(|(i, node)| {
            let pointer = if i == app.selected_index { ">" } else { " " };
            
            let (icon, text, style_color) = match node {
                Node::Task(task) => {
                    let status = if task.is_completed() { "[x]" } else { "[ ]" };
                    let color = if task.is_completed() {
                        Color::DarkGray
                    } else {
                        Color::White
                    };
                    (status, task.content(), color)
                }
                Node::Folder(folder) => {
                    ("[DIR]", folder.name.as_str(), Color::Yellow)
                }
            };

            let line_text = format!("{} {} {}", pointer, icon, text);

            let style = if i == app.selected_index {
                // 选中行：反色高亮
                Style::default()
                    .bg(Color::White)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD)
            } else {
                // 未选中：根据类型着色
                Style::default().fg(style_color)
            };

            ListItem::new(line_text).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!("Items ({})", folder.len()))
    );

    f.render_widget(list, area);
}

fn render_footer(f: &mut Frame, app: &App, area: Rect) {
    let footer_text = match app.mode {
        Mode::Normal => "j/k:移动  g/G:首/尾  x:完成  d:删除  i:新增任务  a:新增文件夹  l/Enter:进入  h:返回  q:退出",
        Mode::InsertTask => "INSERT TASK | 输入任务内容，Enter确认，Esc取消",
        Mode::InsertFolder => "INSERT FOLDER | 输入文件夹名称，Enter确认，Esc取消",
    };

    let footer_style = match app.mode {
        Mode::Normal => Style::default().fg(Color::Green),
        Mode::InsertTask | Mode::InsertFolder => {
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        }
    };

    let mut footer = Paragraph::new(footer_text)
        .style(footer_style)
        .block(Block::default().borders(Borders::ALL));

    // 在 Insert 模式下显示输入内容
    if matches!(app.mode, Mode::InsertTask | Mode::InsertFolder) {
        let input_text = format!("{}\n> {}", footer_text, app.input_buffer);
        footer = Paragraph::new(input_text)
            .style(footer_style)
            .block(Block::default().borders(Borders::ALL));
    }

    f.render_widget(footer, area);
}
