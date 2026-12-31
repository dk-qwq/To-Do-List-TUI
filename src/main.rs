mod app;
mod config;
mod storage;
mod task;
mod utils;

use app::{App, Mode};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEvent, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame, Terminal,
};
use std::io;
use task::Node;
use unicode_width::UnicodeWidthStr;
use utils::EllipsisPosition;

fn main() -> Result<(), io::Error> {
    // Refuse unreadable or invalid state before changing terminal modes.
    let mut app = App::new().map_err(|err| io::Error::other(format!("{err:#}")))?;

    // 设置终端
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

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
                // 仅处理按键按下事件，防止 Windows 下的重复事件
                if key.kind == KeyEventKind::Press {
                    handle_key_event(app, key);
                }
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
            Constraint::Length(3), // 标题栏
            Constraint::Min(0),    // 内容列表区域
            Constraint::Length(3), // 底部提示栏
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
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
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

            let (icon, text, date, style_color) = match node {
                Node::Task(task) => {
                    let status = if task.is_completed() { "[x]" } else { "[ ]" };
                    let color = if task.is_completed() {
                        Color::DarkGray
                    } else {
                        Color::White
                    };
                    (status, task.content(), task.created_at(), color)
                }
                Node::Folder(folder) => (
                    "[DIR]",
                    folder.name.as_str(),
                    folder.created_at(),
                    Color::Yellow,
                ),
            };

            let pre_text = format!("{} {}", pointer, icon);

            let inner_width = area.width.saturating_sub(2) as usize;
            let left_width = pre_text.width();
            let right_width = date.width();
            let mid_width = inner_width - left_width - right_width - 2;

            let display_text = utils::truncate(text, mid_width, EllipsisPosition::End);

            let space_width = inner_width - left_width - right_width - 1 - display_text.width();

            let line = Line::from(vec![
                Span::raw(pre_text),
                Span::raw(" "),
                Span::raw(display_text),
                Span::raw(" ".repeat(space_width)),
                Span::raw(date),
            ]);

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

            ListItem::new(line).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!("Items ({})", folder.len())),
    );

    f.render_widget(list, area);
}

/// 渲染底部提示栏
fn render_footer(f: &mut Frame, app: &App, area: Rect) {
    if app.mode == Mode::Normal {
        if let Some(error) = &app.save_error {
            let text = format!("未保存  r:重试  q:保存后退出  Q:放弃退出 | {error}");
            f.render_widget(Paragraph::new(text).style(Style::default().fg(Color::Red)), area);
            return;
        }
    }
    let footer_style = match app.mode {
        Mode::Normal => Style::default().fg(Color::Green),
        Mode::InsertTask | Mode::InsertFolder => Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    };

    match app.mode {
        Mode::Normal => {
            let footer_text = "j/k:移动  g/G:首/尾  x:完成  d:删除  i:新增任务  a:新增文件夹  l/Enter:进入  h/Backspace:返回  q:退出";
            let footer = Paragraph::new(footer_text)
                .style(footer_style)
                .block(Block::default().borders(Borders::ALL));
            f.render_widget(footer, area);
        }
        Mode::InsertTask | Mode::InsertFolder => {
            let hint_text = match app.mode {
                Mode::InsertTask => "| 输入任务内容，Enter确认，Esc取消",
                Mode::InsertFolder => "| 输入文件夹名称，Enter确认，Esc取消",
                _ => unreachable!(),
            };

            let inner_width = area.width.saturating_sub(2) as usize;

            use unicode_width::UnicodeWidthStr;
            let mut left_width = UnicodeWidthStr::width(app.input_buffer.as_str());
            let right_width = UnicodeWidthStr::width(hint_text);
            left_width = std::cmp::min(left_width, inner_width - right_width);

            let display_text =
                utils::truncate(&app.input_buffer, left_width, EllipsisPosition::Start);

            let space_width = inner_width
                .saturating_sub(left_width)
                .saturating_sub(right_width);

            let line = Line::from(vec![
                Span::raw(display_text),
                Span::raw(" ".repeat(space_width)),
                Span::raw(hint_text),
            ]);

            let footer = Paragraph::new(line)
                .style(footer_style)
                .block(Block::default().borders(Borders::ALL));
            f.render_widget(footer, area);
        }
    }
}
