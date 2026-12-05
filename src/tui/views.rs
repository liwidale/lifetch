use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs};
use ratatui::Frame;

use crate::render::export::parse_ansi_spans;
use crate::render::render_fetch;
use crate::tui::state::{TuiState, TuiTab, ACCENT_PRESETS};

pub fn draw(frame: &mut Frame, state: &TuiState) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(frame.area());

    draw_tabs(frame, root[0], state);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(root[1]);

    draw_controls(frame, body[0], state);
    draw_preview(frame, body[1], state);
    draw_status(frame, root[2], state);
}

fn draw_tabs(frame: &mut Frame, area: Rect, state: &TuiState) {
    let titles: Vec<Line> = TuiTab::ALL.iter().map(|t| Line::from(t.title())).collect();
    let idx = TuiTab::ALL
        .iter()
        .position(|&t| t == state.tab)
        .unwrap_or(0);
    let dirty_flag = if state.dirty { " [modified]" } else { "" };
    let title = format!(" lifetch studio{dirty_flag} ");

    let tabs = Tabs::new(titles)
        .block(Block::default().borders(Borders::ALL).title(title))
        .select(idx)
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_widget(tabs, area);
}

fn draw_controls(frame: &mut Frame, area: Rect, state: &TuiState) {
    let (title, items, selected) = match state.tab {
        TuiTab::Themes => {
            let items: Vec<ListItem> = state
                .themes
                .iter()
                .map(|(t, builtin)| {
                    let tag = if *builtin { "" } else { " (user)" };
                    let active = if t.name.eq_ignore_ascii_case(&state.config.general.theme) {
                        "*"
                    } else {
                        " "
                    };
                    ListItem::new(format!("{active} {}{tag}", t.name))
                })
                .collect();
            (" Themes (Enter to apply) ", items, state.selected_theme)
        }
        TuiTab::Logo => {
            let items = vec![
                ListItem::new(format!("Logo source   : {}", state.config.logo.source)),
                ListItem::new(format!("Logo position : {}", state.config.logo.position)),
                ListItem::new(format!("Layout style  : {}", state.config.layout.style)),
                ListItem::new(format!("Border style  : {}", state.config.layout.border)),
                ListItem::new(format!("Logo coloring : {}", state.config.logo.color_mode)),
            ];
            (
                " Logo & Layout (Left/Right/Space) ",
                items,
                state.selected_logo_item,
            )
        }
        TuiTab::Modules => {
            let items: Vec<ListItem> = state
                .module_order
                .iter()
                .map(|(id, on)| {
                    let check = if *on { "[x]" } else { "[ ]" };
                    ListItem::new(format!("{check} {id}"))
                })
                .collect();
            (
                " Modules (Space toggle, J/K move) ",
                items,
                state.selected_module,
            )
        }
        TuiTab::Style => {
            let accent_label = ACCENT_PRESETS
                .iter()
                .find(|(_, v)| v.eq_ignore_ascii_case(&state.config.colors.accent))
                .map(|(n, _)| *n)
                .unwrap_or(&state.config.colors.accent);
            let items = vec![
                ListItem::new(format!(
                    "Icon pack     : {}",
                    state.config.general.icon_pack
                )),
                ListItem::new(format!("Accent color  : {accent_label}")),
                ListItem::new(format!("Bar style     : {}", state.config.bar.style)),
                ListItem::new(format!("Bar width     : {}", state.config.bar.width)),
                ListItem::new(format!(
                    "Color palette : {}",
                    state.config.layout.color_palette_style
                )),
                ListItem::new(format!(
                    "Clear screen  : {}",
                    if state.config.general.clear_screen {
                        "on"
                    } else {
                        "off"
                    }
                )),
            ];
            (
                " Style & Colors (Left/Right/Space) ",
                items,
                state.selected_style_item,
            )
        }
    };

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(title))
        .highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    let mut list_state = ListState::default();
    list_state.select(Some(selected));
    frame.render_stateful_widget(list, area, &mut list_state);
}

fn draw_preview(frame: &mut Frame, area: Rect, state: &TuiState) {
    let rendered = render_fetch(&state.config, &state.collected, None, false);
    let mut preview_lines: Vec<Line> = Vec::with_capacity(rendered.lines.len());
    for line in &rendered.lines {
        let spans = parse_ansi_spans(line)
            .into_iter()
            .map(|sp| {
                let mut st = Style::default();
                if let Some(fg) = sp.fg {
                    st = st.fg(Color::Rgb(fg.r, fg.g, fg.b));
                }
                if let Some(bg) = sp.bg {
                    st = st.bg(Color::Rgb(bg.r, bg.g, bg.b));
                }
                if sp.bold {
                    st = st.add_modifier(Modifier::BOLD);
                }
                if sp.dim {
                    st = st.add_modifier(Modifier::DIM);
                }
                Span::styled(sp.text, st)
            })
            .collect::<Vec<_>>();
        preview_lines.push(Line::from(spans));
    }

    let preview = Paragraph::new(Text::from(preview_lines)).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Live Preview "),
    );
    frame.render_widget(preview, area);
}

fn draw_status(frame: &mut Frame, area: Rect, state: &TuiState) {
    let msg = if state.confirm_quit {
        "Unsaved changes. Press q again to discard and quit, or s to save.".to_string()
    } else {
        state.status_message.clone()
    };
    let bar = Paragraph::new(Line::from(vec![
        Span::styled(" ", Style::default()),
        Span::styled(msg, Style::default().fg(Color::Gray)),
    ]));
    frame.render_widget(bar, area);
}
