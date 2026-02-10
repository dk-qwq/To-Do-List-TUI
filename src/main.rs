mod task;
mod config;
mod storage;
mod app;

use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEvent},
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
use app::{App, Mode};
use task::Node;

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

/// 分发键盘事件到对应的处理函数
fn handle_key_event(app: &mut App, key: KeyEvent) {
    match app.mode {
        Mode::Normal => app::handle_normal_mode(app, key),
        Mode::InsertTask => app::handle_insert_task_mode(app, key),
        Mode::InsertFolder => app::handle_insert_folder_mode(app, key),
    }
}

/// 主 UI 布局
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

/// 渲染标题栏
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

/// 渲染任务列表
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

/// 渲染底部提示栏
fn render_footer(f: &mut Frame, app: &App, area: Rect) {
    let footer_style = match app.mode {
        Mode::Normal => Style::default().fg(Color::Green),
        Mode::InsertTask | Mode::InsertFolder => {
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        }
    };

    match app.mode {
        Mode::Normal => {
            let footer_text = "j/k:移动  g/G:首/尾  x:完成  d:删除  i:新增任务  a:新增文件夹  l/Enter:进入  h:返回  q:退出";
            let footer = Paragraph::new(footer_text)
                .style(footer_style)
                .block(Block::default().borders(Borders::ALL));
            f.render_widget(footer, area);
        }
        Mode::InsertTask => {
            let hint_text = "输入任务内容，Enter确认，Esc取消";
            let display_text = format!("{} | {}", app.input_buffer, hint_text);
            let footer = Paragraph::new(display_text)
                .style(footer_style)
                .block(Block::default().borders(Borders::ALL).title("输入框"));
            f.render_widget(footer, area);
        }
        Mode::InsertFolder => {
            let hint_text = "输入文件夹名称，Enter确认，Esc取消";
            let display_text = format!("{} | {}", app.input_buffer, hint_text);
            let footer = Paragraph::new(display_text)
                .style(footer_style)
                .block(Block::default().borders(Borders::ALL).title("输入框"));
            f.render_widget(footer, area);
        }
    }
}
