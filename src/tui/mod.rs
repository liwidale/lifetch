pub mod file_dialog;
pub mod state;
pub mod views;

use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::collector::CollectionResult;
use crate::config::save_config;
use crate::config::schema::Config;
use crate::tui::file_dialog::pick_logo_file;
use crate::tui::state::{TuiState, TuiTab};
use crate::tui::views::UiRegions;

pub fn run_tui(
    config: Config,
    config_path: PathBuf,
    collected: CollectionResult,
) -> Result<(), String> {
    enable_raw_mode().map_err(|e| {
        format!("could not enable terminal raw mode ({e}) — run inside an interactive terminal")
    })?;
    let mut stdout = io::stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableBracketedPaste
    )
    .map_err(|e| {
        format!("could not enter alternate screen ({e}) — check terminal compatibility")
    })?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|e| {
        format!("could not initialize TUI backend ({e}) — check terminal environment")
    })?;

    let mut state = TuiState::new(config, config_path, collected);
    let loop_result = event_loop(&mut terminal, &mut state);

    let _ = disable_raw_mode();
    let _ = execute!(
        terminal.backend_mut(),
        DisableBracketedPaste,
        DisableMouseCapture,
        LeaveAlternateScreen
    );
    let _ = terminal.show_cursor();

    loop_result
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut TuiState,
) -> Result<(), String> {
    let mut regions = UiRegions::default();
    let mut burst_buf = String::new();
    let mut burst_last = Instant::now();

    loop {
        if state.request_file_picker {
            state.request_file_picker = false;
            if let Some(path) = open_native_picker(terminal) {
                state.apply_logo_file(&path);
            }
        }

        terminal
            .draw(|f| {
                regions = views::draw(f, state);
            })
            .map_err(|e| format!("TUI draw error ({e}) — resize terminal and retry"))?;

        if !event::poll(Duration::from_millis(80))
            .map_err(|e| format!("terminal input error ({e})"))?
        {
            if !burst_buf.is_empty() && burst_last.elapsed() >= Duration::from_millis(60) {
                let candidate = std::mem::take(&mut burst_buf);
                let _ = state.handle_dropped_text(&candidate);
            }
            continue;
        }

        match event::read().map_err(|e| format!("input read error ({e})"))? {
            Event::Paste(text) => {
                burst_buf.clear();
                if !state.handle_dropped_text(&text) {
                    state.status_message = "Dropped text is not an existing file path".to_string();
                }
            }
            Event::Mouse(mouse) => {
                if state.modal.is_some() {
                    continue;
                }
                handle_mouse(mouse.kind, mouse.column, mouse.row, &regions, state);
            }
            Event::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if state.modal.is_some() {
                    handle_modal_key(key.code, key.modifiers, state);
                    continue;
                }

                // Fallback for legacy conhost terminals that emit drag-and-drop as rapid keystrokes.
                if let KeyCode::Char(ch) = key.code {
                    if !key.modifiers.contains(KeyModifiers::CONTROL)
                        && !key.modifiers.contains(KeyModifiers::ALT)
                    {
                        if !burst_buf.is_empty() && burst_last.elapsed() < Duration::from_millis(45)
                        {
                            burst_buf.push(ch);
                            burst_last = Instant::now();
                            continue;
                        }
                        if ch == '"' || ch == '\'' {
                            burst_buf.clear();
                            burst_buf.push(ch);
                            burst_last = Instant::now();
                            continue;
                        }
                    }
                }
                if !burst_buf.is_empty() {
                    let candidate = std::mem::take(&mut burst_buf);
                    if state.handle_dropped_text(&candidate) {
                        continue;
                    }
                }

                if handle_main_key(key.code, key.modifiers, state) {
                    break;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn open_native_picker(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Option<PathBuf> {
    let _ = disable_raw_mode();
    let _ = execute!(
        terminal.backend_mut(),
        DisableBracketedPaste,
        DisableMouseCapture
    );
    let chosen = pick_logo_file();
    let _ = enable_raw_mode();
    let _ = execute!(
        terminal.backend_mut(),
        EnableMouseCapture,
        EnableBracketedPaste
    );
    let _ = terminal.clear();
    chosen
}

fn handle_mouse(
    kind: MouseEventKind,
    col: u16,
    row: u16,
    regions: &UiRegions,
    state: &mut TuiState,
) {
    match kind {
        MouseEventKind::ScrollUp => state.move_up(),
        MouseEventKind::ScrollDown => state.move_down(),
        MouseEventKind::Down(MouseButton::Left) => {
            let ta = regions.tabs_area;
            if row >= ta.y && row < ta.y + ta.height && col >= ta.x && col < ta.x + ta.width {
                for (i, &(x0, x1)) in regions.tab_bounds.iter().enumerate() {
                    if col >= x0 && col < x1 {
                        state.tab = TuiTab::ALL[i];
                        return;
                    }
                }
            }

            let ca = regions.controls_area;
            if row > ca.y
                && row < ca.y + ca.height.saturating_sub(1)
                && col > ca.x
                && col < ca.x + ca.width
            {
                let clicked = (row - ca.y - 1) as usize;
                if clicked < state.current_list_len() {
                    let was_selected = state.selected_index() == clicked;
                    state.set_selected(clicked);
                    if was_selected || state.tab == TuiTab::Themes {
                        state.activate(false, true);
                    }
                }
            }
        }
        MouseEventKind::Down(MouseButton::Right) => {
            let ca = regions.controls_area;
            if row > ca.y
                && row < ca.y + ca.height.saturating_sub(1)
                && col > ca.x
                && col < ca.x + ca.width
            {
                let clicked = (row - ca.y - 1) as usize;
                if clicked < state.current_list_len() {
                    state.set_selected(clicked);
                    state.activate(false, true);
                }
            }
        }
        _ => {}
    }
}

fn handle_modal_key(code: KeyCode, modifiers: KeyModifiers, state: &mut TuiState) {
    match code {
        KeyCode::Esc => {
            state.modal = None;
        }
        KeyCode::Enter => {
            state.commit_modal();
        }
        KeyCode::Backspace => {
            if let Some(m) = &mut state.modal {
                m.backspace();
            }
        }
        KeyCode::Delete => {
            if let Some(m) = &mut state.modal {
                m.delete();
            }
        }
        KeyCode::Left => {
            if let Some(m) = &mut state.modal {
                m.move_left();
            }
        }
        KeyCode::Right => {
            if let Some(m) = &mut state.modal {
                m.move_right();
            }
        }
        KeyCode::Home => {
            if let Some(m) = &mut state.modal {
                m.move_home();
            }
        }
        KeyCode::End => {
            if let Some(m) = &mut state.modal {
                m.move_end();
            }
        }
        KeyCode::Char('u') if modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(m) = &mut state.modal {
                m.clear();
            }
        }
        KeyCode::Char(ch) if !modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(m) = &mut state.modal {
                m.insert_char(ch);
            }
        }
        _ => {}
    }
}

fn handle_main_key(code: KeyCode, modifiers: KeyModifiers, state: &mut TuiState) -> bool {
    match code {
        KeyCode::Char('q') | KeyCode::Char('й') | KeyCode::Esc => {
            if state.dirty && !state.confirm_quit {
                state.confirm_quit = true;
            } else {
                return true;
            }
        }
        KeyCode::Char('c') | KeyCode::Char('с') if modifiers.contains(KeyModifiers::CONTROL) => {
            return true;
        }
        KeyCode::Tab => state.tab = state.tab.next(),
        KeyCode::BackTab => state.tab = state.tab.prev(),
        KeyCode::Char('1') => state.tab = TuiTab::Themes,
        KeyCode::Char('2') => state.tab = TuiTab::Logo,
        KeyCode::Char('3') => state.tab = TuiTab::Modules,
        KeyCode::Char('4') => state.tab = TuiTab::Colors,
        KeyCode::Char('5') => state.tab = TuiTab::Personal,
        KeyCode::Char('o') | KeyCode::Char('щ') => {
            state.request_file_picker = true;
        }
        KeyCode::Up if modifiers.contains(KeyModifiers::SHIFT) => state.reorder_module(true),
        KeyCode::Down if modifiers.contains(KeyModifiers::SHIFT) => state.reorder_module(false),
        KeyCode::Char('K') | KeyCode::Char('Л') => state.reorder_module(true),
        KeyCode::Char('J') | KeyCode::Char('О') => state.reorder_module(false),
        KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('л') => state.move_up(),
        KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('о') => state.move_down(),
        KeyCode::Enter => state.activate(false, true),
        KeyCode::Char(' ') => state.activate(false, false),
        KeyCode::Right => state.activate(false, false),
        KeyCode::Left => state.activate(true, false),
        KeyCode::Char('r') | KeyCode::Char('к') => state.reset(),
        KeyCode::Char('s') | KeyCode::Char('ы') => {
            match save_config(&state.config_path, &state.config) {
                Ok(()) => {
                    state.dirty = false;
                    state.confirm_quit = false;
                    state.original = state.config.clone();
                    state.status_message =
                        format!("Saved configuration to {}", state.config_path.display());
                }
                Err(err) => {
                    state.status_message = format!("Save failed: {err}");
                }
            }
        }
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use std::collections::BTreeMap;

    #[test]
    fn tui_renders_all_tabs_modals_and_updates_quote_and_color() {
        let collected = CollectionResult {
            username: "dev".into(),
            hostname: "win11".into(),
            modules: BTreeMap::new(),
            total_ms: 1.0,
        };
        let mut state = TuiState::new(Config::default(), PathBuf::from("test.toml"), collected);
        let backend = TestBackend::new(110, 32);
        let mut terminal = Terminal::new(backend).unwrap();

        for tab in TuiTab::ALL {
            state.tab = *tab;
            terminal
                .draw(|f| {
                    let _ = views::draw(f, &mut state);
                })
                .unwrap();
        }

        // Test custom HEX color input modal.
        state.tab = TuiTab::Colors;
        state.selected_color_item = 0;
        state.activate(false, true);
        assert!(state.modal.is_some());
        if let Some(m) = &mut state.modal {
            m.clear();
            m.insert_str("#FF6B9D");
        }
        state.commit_modal();
        assert_eq!(state.config.colors.accent, "#FF6B9D");

        // Test custom quote input modal auto-enables quote module.
        state.tab = TuiTab::Personal;
        state.selected_personal_item = 0;
        state.activate(false, true);
        if let Some(m) = &mut state.modal {
            m.clear();
            m.insert_str("Keep it simple.");
        }
        state.commit_modal();
        assert_eq!(state.config.modules_config.custom_quote, "Keep it simple.");
        assert!(state
            .collected
            .modules
            .get("quote")
            .and_then(|m| m.data.as_ref())
            .is_some());

        // Test module reordering.
        state.tab = TuiTab::Modules;
        let first_before = state.module_order[0].clone();
        state.selected_module = 1;
        state.reorder_module(true);
        assert_eq!(state.module_order[1].0, first_before.0);
        assert!(state.dirty);
    }
}
