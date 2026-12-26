use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

struct App {
    current: PathBuf,
    entries: Vec<PathBuf>,
    selected: usize,
    list_state: ratatui::widgets::ListState,
    status: String,
    input_mode: bool,
    input_buffer: String,
    input_kind: char,
    confirm_delete: bool,
}

impl App {
    fn new() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        let mut app = Self { current: PathBuf::from(home), entries: vec![], selected: 0, list_state: ratatui::widgets::ListState::default(), status: String::new(), input_mode: false, input_buffer: String::new(), input_kind: 'f', confirm_delete: false };
        app.refresh();
        app.list_state.select(Some(0));
        app
    }
    fn refresh(&mut self) {
        self.entries.clear();
        match fs::read_dir(&self.current) {
            Ok(rd) => {
                for e in rd.flatten() { self.entries.push(e.path()); }
                self.entries.sort_by(|a, b| {
                    let ad = a.is_dir(); let bd = b.is_dir();
                    if ad != bd { return bd.cmp(&ad); }
                    a.file_name().cmp(&b.file_name())
                });
                self.status = format!("{} items", self.entries.len());
            }
            Err(e) => self.status = format!("Error: {e}"),
        }
        if self.selected >= self.entries.len() { self.selected = self.entries.len().saturating_sub(1); }
        self.list_state.select(Some(self.selected));
    }
    fn navigate(&mut self, p: PathBuf) {
        if p.is_dir() { self.current = p; self.selected = 0; self.list_state = ratatui::widgets::ListState::default(); self.list_state.select(Some(0)); self.refresh(); }
        else {
            let _ = std::process::Command::new("xdg-open").arg(&p).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
            self.status = format!("Opening: {}", p.display());
        }
    }
    fn delete_selected(&mut self) {
        if let Some(p) = self.entries.get(self.selected).cloned() {
            let res = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
            match res {
                Ok(_) => { self.status = format!("Deleted: {}", p.display()); self.refresh(); }
                Err(e) => self.status = format!("Delete error: {e}"),
            }
        }
    }
    fn create_new(&mut self) {
        let name = self.input_buffer.trim();
        if name.is_empty() { self.status = "Empty name".into(); self.input_mode = false; return; }
        let target = self.current.join(name);
        let res = if self.input_kind == 'd' { fs::create_dir(&target) } else { fs::write(&target, "") };
        match res {
            Ok(_) => { self.status = format!("Created: {}", target.display()); self.refresh(); }
            Err(e) => self.status = format!("Create error: {e}"),
        }
        self.input_mode = false;
        self.input_buffer.clear();
    }
}

fn main() -> std::io::Result<()> {
    crossterm::terminal::enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen, crossterm::event::EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let mut app = App::new();
    loop {
        terminal.draw(|f| ui(f, &mut app))?;
        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press {
                    if app.input_mode {
                        match k.code {
                            KeyCode::Enter => app.create_new(),
                            KeyCode::Esc => { app.input_mode = false; app.input_buffer.clear(); app.status = "Cancelled".into(); }
                            KeyCode::Backspace => { app.input_buffer.pop(); }
                            KeyCode::Char(c) => {
                                if app.input_kind == '?' && app.input_buffer.is_empty() && (c == 'f' || c == 'd') {
                                    app.input_kind = c;
                                    app.input_buffer.clear();
                                    app.status = if c == 'd' { "Folder name:".into() } else { "File name (ext ok):".into() };
                                } else {
                                    app.input_buffer.push(c);
                                }
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if app.confirm_delete {
                        match k.code {
                            KeyCode::Char('y') | KeyCode::Char('Y') => { app.delete_selected(); app.confirm_delete = false; }
                            _ => { app.confirm_delete = false; app.status = "Cancelled".into(); }
                        }
                        continue;
                    }
                    match k.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Up => { if app.selected > 0 { app.selected -= 1; app.list_state.select(Some(app.selected)); } }
                        KeyCode::Down => { if app.selected + 1 < app.entries.len() { app.selected += 1; app.list_state.select(Some(app.selected)); } }
                        KeyCode::Right | KeyCode::Char('l') => { if let Some(p) = app.entries.get(app.selected).cloned() { if p.is_dir() { app.navigate(p); } } }
                        KeyCode::Enter => { if let Some(p) = app.entries.get(app.selected).cloned() { if !p.is_dir() { let _ = std::process::Command::new("xdg-open").arg(&p).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); app.status = format!("Running: {}", p.display()); } } }
                        KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => {
                            if let Some(p) = app.current.parent() { let p = p.to_path_buf(); app.navigate(p); }
                        }
                        KeyCode::Char('r') => app.refresh(),
                        KeyCode::Char('n') => { app.input_mode = true; app.input_kind = '?'; app.input_buffer.clear(); app.status = "Type f (file) or d (folder), then name:".into(); }
                        KeyCode::Char('d') => { app.confirm_delete = true; app.status = "Delete? (y/n)".into(); }

                        KeyCode::Home | KeyCode::Char('g') => { app.selected = 0; app.list_state.select(Some(0)); }
                        KeyCode::End | KeyCode::Char('G') => { if !app.entries.is_empty() { app.selected = app.entries.len()-1; app.list_state.select(Some(app.selected)); } }
                        _ => {}
                    }
                }
            }
        }
    }
    crossterm::terminal::disable_raw_mode()?;
    crossterm::execute!(terminal.backend_mut(), crossterm::terminal::LeaveAlternateScreen, crossterm::event::DisableMouseCapture)?;
    Ok(())
}

fn ui(f: &mut Frame, app: &mut App) {
    let chunks = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(3), Constraint::Min(0), Constraint::Length(1)]).split(f.area());
    f.render_widget(Paragraph::new(app.current.display().to_string()).block(Block::default().borders(Borders::ALL).title("ked-rust-fm")), chunks[0]);
    let items: Vec<ListItem> = app.entries.iter().enumerate().map(|(i, p)| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        let icon = if p.is_dir() { "📁" } else { "📄" };
        let size = if p.is_file() { fs::metadata(p).map(|m| fmt(m.len())).unwrap_or_default() } else { String::new() };
        let line = format!("{icon} {name}  {size}");
        let mut li = ListItem::new(line);
        if i == app.selected { li = li.style(Style::default().fg(Color::Black).bg(Color::Cyan)); }
        li
    }).collect();
    f.render_stateful_widget(List::new(items).block(Block::default().borders(Borders::ALL).title("Files")), chunks[1], &mut app.list_state);
    let bar = if app.input_mode {
        format!("{}: {}_", app.status, app.input_buffer)
    } else if app.confirm_delete {
        format!("{} {}", app.status, app.entries.get(app.selected).map(|p| p.display().to_string()).unwrap_or_default())
    } else {
        format!("{}  |  Up/Down Left/Right Enter n d r q", app.status)
    };
    f.render_widget(Paragraph::new(bar), chunks[2]);
}

fn fmt(bytes: u64) -> String {
    const KB: u64 = 1024; const MB: u64 = KB*1024; const GB: u64 = MB*1024;
    if bytes >= GB { format!("{:.1}G", bytes as f64/GB as f64) }
    else if bytes >= MB { format!("{:.1}M", bytes as f64/MB as f64) }
    else if bytes >= KB { format!("{:.1}K", bytes as f64/KB as f64) }
    else { format!("{bytes}B") }
}
