pub mod state;
pub mod views;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::collector::CollectionResult;
use crate::config::save_config;
use crate::config::schema::Config;
use crate::tui::state::{TuiState, TuiTab};

pub fn run_tui(
    config: Config,
    config_path: PathBuf,
    collected: CollectionResult,
) -> Result<(), String> {
    enable_raw_mode().map_err(|e| {
        format!("could not enable terminal raw mode ({e}) — run inside an interactive terminal")
    })?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).map_err(|e| {
        format!("could not enter alternate screen ({e}) — check terminal compatibility")
    })?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|e| {
        format!("could not initialize TUI backend ({e}) — check terminal environment")
    })?;

    let mut state = TuiState::new(config, config_path, collected);
    let loop_result = event_loop(&mut terminal, &mut state);

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    loop_result
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut TuiState,
) -> Result<(), String> {
    loop {
        terminal
            .draw(|f| views::draw(f, state))
            .map_err(|e| format!("TUI draw error ({e}) — resize terminal and retry"))?;

        if !event::poll(Duration::from_millis(200))
            .map_err(|e| format!("terminal input error ({e})"))?
        {
            continue;
        }

        let Event::Key(key) = event::read().map_err(|e| format!("input read error ({e})"))? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                if state.dirty && !state.confirm_quit {
                    state.confirm_quit = true;
                } else {
                    break;
                }
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
            KeyCode::Tab => state.tab = state.tab.next(),
            KeyCode::BackTab => state.tab = state.tab.prev(),
            KeyCode::Char('1') => state.tab = TuiTab::Themes,
            KeyCode::Char('2') => state.tab = TuiTab::Logo,
            KeyCode::Char('3') => state.tab = TuiTab::Modules,
            KeyCode::Char('4') => state.tab = TuiTab::Style,
            KeyCode::Up if key.modifiers.contains(KeyModifiers::SHIFT) => {
                state.reorder_module(true)
            }
            KeyCode::Down if key.modifiers.contains(KeyModifiers::SHIFT) => {
                state.reorder_module(false)
            }
            KeyCode::Char('K') => state.reorder_module(true),
            KeyCode::Char('J') => state.reorder_module(false),
            KeyCode::Up | KeyCode::Char('k') => state.move_up(),
            KeyCode::Down | KeyCode::Char('j') => state.move_down(),
            KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ') => state.activate(false),
            KeyCode::Left => state.activate(true),
            KeyCode::Char('r') => state.reset(),
            KeyCode::Char('s') => match save_config(&state.config_path, &state.config) {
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
            },
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use std::collections::BTreeMap;

    #[test]
    fn tui_renders_all_tabs_and_updates_state() {
        let collected = CollectionResult {
            username: "dev".into(),
            hostname: "win11".into(),
            modules: BTreeMap::new(),
            total_ms: 1.0,
        };
        let mut state = TuiState::new(Config::default(), PathBuf::from("test.toml"), collected);
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();

        for tab in TuiTab::ALL {
            state.tab = *tab;
            terminal.draw(|f| views::draw(f, &state)).unwrap();
        }

        state.tab = TuiTab::Modules;
        let first_before = state.module_order[0].clone();
        state.selected_module = 1;
        state.reorder_module(true);
        assert_eq!(state.module_order[1].0, first_before.0);
        assert!(state.dirty);
    }
}
