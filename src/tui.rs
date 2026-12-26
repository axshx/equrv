use std::fs;
use std::time::{Duration, Instant};

use anyhow::Result;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::settings::{self, Settings};
use crate::theme::Palette;

const BAND_LABELS: [&str; 10] = ["31", "63", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
const REFRESH_EVERY: Duration = Duration::from_millis(400);

const HELP_LINES: &[&str] = &[
    "h / l   ← / →     choose band",
    "j / k   ↓ / ↑     adjust · 0.5 dB",
    "J / K             fine · 0.1 dB",
    "[ / ]             preamp",
    "0                 reset band",
    "r                 flat preset",
    "p / s             presets / save",
    "b                 bypass",
    "space             hide controls",
    "q                 quit",
];

enum Screen {
    Bands,
    Presets(usize),
    Save(String),
    Help,
}

struct App {
    settings: Settings,
    palette: Palette,
    selected: usize,
    screen: Screen,
    hide_details: bool,
    daemon_running: bool,
    err: Option<String>,
}

pub fn run(palette: Palette) -> Result<()> {
    let mut app = App {
        settings: settings::read()?,
        palette,
        selected: 4,
        screen: Screen::Bands,
        hide_details: false,
        daemon_running: daemon_running(),
        err: None,
    };

    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    let mut next_refresh = Instant::now() + REFRESH_EVERY;

    loop {
        terminal.draw(|frame| draw(app, frame))?;

        let timeout = next_refresh.saturating_duration_since(Instant::now());
        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && app.handle_key(key)
        {
            return Ok(());
        }

        if Instant::now() >= next_refresh {
            if let Ok(s) = settings::read() {
                app.settings = s;
            }
            app.daemon_running = daemon_running();
            next_refresh = Instant::now() + REFRESH_EVERY;
        }
    }
}

fn daemon_running() -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(cmdline) = fs::read_to_string(entry.path().join("cmdline")) else {
            continue;
        };
        // arguments in /proc end with a null byte
        if cmdline.ends_with("equrv\0--daemon\0") {
            return true;
        }
    }
    false
}

impl App {
    fn save(&mut self) {
        self.err = settings::write(&self.settings).err().map(|e| e.to_string());
    }

    // returns true when the user wants to quit
    fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        match self.screen {
            Screen::Bands => self.handle_bands_key(key.code),
            Screen::Presets(_) => {
                self.handle_presets_key(key.code);
                false
            }
            Screen::Save(_) => {
                self.handle_save_key(key);
                false
            }
            Screen::Help => {
                self.screen = Screen::Bands;
                false
            }
        }
    }

    fn handle_bands_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Char('q') => return true,
            KeyCode::Left | KeyCode::Char('h') => self.selected = (self.selected + 9) % 10,
            KeyCode::Right | KeyCode::Char('l') => self.selected = (self.selected + 1) % 10,
            KeyCode::Char('p') => self.screen = Screen::Presets(0),
            KeyCode::Char('s') => self.screen = Screen::Save(String::new()),
            KeyCode::Char('?') => self.screen = Screen::Help,
            KeyCode::Char(' ') => self.hide_details = !self.hide_details,
            KeyCode::Esc => self.err = None,
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('+') => {
                self.settings.adjust(self.selected, 0.5);
                self.save();
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('-') => {
                self.settings.adjust(self.selected, -0.5);
                self.save();
            }
            KeyCode::Char('K') => {
                self.settings.adjust(self.selected, 0.1);
                self.save();
            }
            KeyCode::Char('J') => {
                self.settings.adjust(self.selected, -0.1);
                self.save();
            }
            KeyCode::Char(']') => {
                self.settings.adjust_preamp(0.5);
                self.save();
            }
            KeyCode::Char('[') => {
                self.settings.adjust_preamp(-0.5);
                self.save();
            }
            KeyCode::Char('0') => {
                self.settings.gains_db[self.selected] = 0.0;
                self.save();
            }
            KeyCode::Char('b') => {
                self.settings.bypass = !self.settings.bypass;
                self.save();
            }
            KeyCode::Char('r') => {
                self.settings.reset_flat();
                self.save();
            }
            _ => {}
        }
        false
    }

    fn handle_presets_key(&mut self, code: KeyCode) {
        let Screen::Presets(cursor) = &mut self.screen else {
            return;
        };
        let count = self.settings.preset_names().len();
        match code {
            KeyCode::Esc | KeyCode::Char('p') | KeyCode::Char('q') => self.screen = Screen::Bands,
            KeyCode::Up | KeyCode::Char('k') => *cursor = (*cursor + count - 1) % count,
            KeyCode::Down | KeyCode::Char('j') => *cursor = (*cursor + 1) % count,
            KeyCode::Enter => {
                let chosen = self.settings.preset_names()[*cursor].to_string();
                let _ = self.settings.load_preset(&chosen);
                self.save();
                self.screen = Screen::Bands;
            }
            _ => {}
        }
    }

    fn handle_save_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.err = None;
                self.screen = Screen::Bands;
            }
            KeyCode::Backspace => {
                if let Screen::Save(input) = &mut self.screen {
                    input.pop();
                }
            }
            KeyCode::Enter => {
                let Screen::Save(input) = &self.screen else {
                    return;
                };
                if let Err(err) = self.settings.save_preset(&input.clone()) {
                    self.err = Some(err.to_string());
                    return;
                }
                self.save();
                if self.err.is_none() {
                    self.screen = Screen::Bands;
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Screen::Save(input) = &mut self.screen {
                    input.push(c);
                }
            }
            _ => {}
        }
    }

    fn accent(&self) -> Style {
        Style::default().fg(self.palette.accent)
    }

    fn muted(&self) -> Style {
        Style::default().fg(self.palette.muted)
    }

    fn track(&self) -> Style {
        Style::default().fg(self.palette.track)
    }
}

fn draw(app: &App, frame: &mut Frame) {
    let area = frame.area();
    let (mut lines, align) = match &app.screen {
        Screen::Bands => (bands_lines(app), Alignment::Center),
        Screen::Presets(cursor) => (presets_lines(app, *cursor), Alignment::Left),
        Screen::Save(input) => (save_lines(app, input), Alignment::Center),
        Screen::Help => (help_lines(app), Alignment::Left),
    };

    if let Some(err) = &app.err {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(err.as_str(), app.muted())));
    }

    if !matches!(app.screen, Screen::Bands) {
        render_centered(frame, area, lines, align);
        return;
    }

    let chunks = Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).split(area);
    render_centered(frame, chunks[0], lines, Alignment::Center);

    let hints =
        if app.hide_details { "" } else { "←→ band  ↑↓ gain  p presets  s save  b bypass  ? help  q quit" };
    let warning = if app.daemon_running { "" } else { "daemon not running · equrv --daemon" };
    let footer = vec![Line::from(Span::styled(hints, app.muted())), Line::from(Span::styled(warning, app.accent()))];
    frame.render_widget(Paragraph::new(footer).alignment(Alignment::Center), chunks[1]);
}

fn bands_lines(app: &App) -> Vec<Line<'static>> {
    const CELL: usize = 6;
    const ROWS: usize = 13;

    let s = &app.settings;
    let mut title = s.preset.clone();
    if s.is_modified() {
        title.push_str(" ·");
    }
    if s.bypass {
        title.push_str(" / bypass");
    }

    let mut lines = vec![
        Line::from(Span::styled("e q u r v", app.accent())),
        Line::from(""),
        Line::from(Span::styled(title, app.muted())),
        Line::from(""),
    ];

    for row in (0..ROWS).rev() {
        let spans: Vec<Span<'static>> = s
            .gains_db
            .iter()
            .enumerate()
            .map(|(i, &gain)| {
                let symbol = bar_cell(gain, row, ROWS);
                let style = if s.bypass {
                    app.track()
                } else if i == app.selected && !app.hide_details {
                    app.accent()
                } else {
                    app.muted()
                };
                Span::styled(format!("{symbol:^CELL$}"), style)
            })
            .collect();
        lines.push(Line::from(spans));
    }

    let label_spans: Vec<Span<'static>> = BAND_LABELS
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let style = if i == app.selected && !app.hide_details { app.accent() } else { app.muted() };
            Span::styled(format!("{label:^CELL$}"), style)
        })
        .collect();
    lines.push(Line::from(""));
    lines.push(Line::from(label_spans));
    lines.push(Line::from(""));

    if app.hide_details {
        lines.push(Line::from(" "));
    } else {
        let label = BAND_LABELS[app.selected];
        let freq = match label.strip_suffix('k') {
            Some(khz) => format!("{khz} kHz"),
            None => format!("{label} Hz"),
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{freq}  {:+.1}", s.gains_db[app.selected]), app.accent()),
            Span::styled(format!("   /   pre {:+.1} dB", s.preamp_db), app.muted()),
        ]));
    }
    lines
}

fn presets_lines(app: &App, cursor: usize) -> Vec<Line<'static>> {
    const LIMIT: usize = 9;
    let names = app.settings.preset_names();
    let start = cursor.saturating_add(1).saturating_sub(LIMIT);
    let end = (start + LIMIT).min(names.len());

    let mut lines = vec![Line::from(Span::styled("presets", app.accent())), Line::from("")];
    for (i, &name) in names.iter().enumerate().take(end).skip(start) {
        if i == cursor {
            lines.push(Line::from(Span::styled(format!("›  {name}"), app.accent())));
        } else {
            lines.push(Line::from(Span::styled(format!("   {name}"), app.muted())));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("↑ ↓ choose · enter to apply · esc", app.muted())));
    lines
}

fn save_lines(app: &App, input: &str) -> Vec<Line<'static>> {
    vec![
        Line::from(Span::styled("save preset", app.accent())),
        Line::from(""),
        Line::from(format!("{input}_")),
        Line::from(""),
        Line::from(Span::styled("enter to save · esc to return", app.muted())),
    ]
}

fn help_lines(app: &App) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(Span::styled("help", app.accent())), Line::from("")];
    for &line in HELP_LINES {
        lines.push(Line::from(line));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("any key to return", app.muted())));
    lines
}

fn render_centered(frame: &mut Frame, area: Rect, lines: Vec<Line<'_>>, align: Alignment) {
    let width = lines.iter().map(Line::width).max().unwrap_or(0).min(area.width as usize) as u16;
    let height = lines.len().min(area.height as usize) as u16;
    let rect = Rect { x: area.x + (area.width - width) / 2, y: area.y + (area.height - height) / 2, width, height };
    frame.render_widget(Paragraph::new(lines).alignment(align), rect);
}

// draws one row of a bar covering -12..+12 dB bottom-up, in eighths of a cell
fn bar_cell(gain: f64, row: usize, rows: usize) -> &'static str {
    const BLOCKS: [&str; 9] = ["  ", "▁▁", "▂▂", "▃▃", "▄▄", "▅▅", "▆▆", "▇▇", "██"];
    let units = ((gain + 12.0) / 24.0 * (rows * 8) as f64).round() as isize;
    let fill = (units - (row * 8) as isize).clamp(0, 8) as usize;
    BLOCKS[fill]
}
