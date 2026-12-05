use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Tabs, Wrap};
use ratatui::Frame;

use crate::render::color::parse_color;
use crate::render::export::parse_ansi_spans;
use crate::tui::state::{current_logo_color_token, InputModal, TuiState, TuiTab, COLOR_PRESETS};

#[derive(Debug, Clone, Copy, Default)]
pub struct UiRegions {
    pub tabs_area: Rect,
    pub controls_area: Rect,
    pub tab_bounds: [(u16, u16); 5],
}

pub fn draw(frame: &mut Frame, state: &mut TuiState) -> UiRegions {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(frame.area());

    let tab_bounds = draw_tabs(frame, root[0], state);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(root[1]);

    let preview_inner_w = body[1].width.saturating_sub(2) as usize;
    state.ensure_preview(preview_inner_w);

    draw_controls(frame, body[0], state);
    draw_preview(frame, body[1], state);
    draw_status(frame, root[2], state);

    if let Some(modal) = &state.modal {
        draw_modal(frame, modal);
    }

    UiRegions {
        tabs_area: root[0],
        controls_area: body[0],
        tab_bounds,
    }
}

fn draw_tabs(frame: &mut Frame, area: Rect, state: &TuiState) -> [(u16, u16); 5] {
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

    let mut bounds = [(0u16, 0u16); 5];
    let mut cursor_x = area.x + 1;
    for (i, tab) in TuiTab::ALL.iter().enumerate() {
        let w = tab.title().len() as u16 + 2;
        bounds[i] = (cursor_x, cursor_x.saturating_add(w));
        cursor_x = cursor_x.saturating_add(w + 1);
    }
    bounds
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
            (" Themes (Click or Enter) ", items, state.selected_theme)
        }
        TuiTab::Logo => {
            let short_src = shorten_display(&state.config.logo.source, 24);
            let width_str = state
                .config
                .logo
                .width
                .map(|w| format!("{w} cols"))
                .unwrap_or_else(|| "auto (32)".into());
            let items = vec![
                ListItem::new(Line::from(vec![
                    Span::styled(
                        "[+] ",
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("Browse image / art file..."),
                ])),
                ListItem::new(format!("Custom path   : {short_src}")),
                ListItem::new(format!("Built-in logo : {}", state.config.logo.source)),
                ListItem::new(format!("Image width   : {width_str}")),
                ListItem::new(format!("Logo position : {}", state.config.logo.position)),
                ListItem::new(format!("Renderer      : {}", state.config.logo.renderer)),
                ListItem::new(format!("Layout style  : {}", state.config.layout.style)),
                ListItem::new(format!("Border style  : {}", state.config.layout.border)),
                ListItem::new(format!("Logo coloring : {}", state.config.logo.color_mode)),
            ];
            (
                " Logo & Layout (Drop file or Enter) ",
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
                " Modules (Space toggle, Shift+Up/Down) ",
                items,
                state.selected_module,
            )
        }
        TuiTab::Colors => {
            let logo_token = current_logo_color_token(&state.config);
            let items = vec![
                color_row("Accent color  ", &state.config.colors.accent),
                header_color_row(
                    "Header color  ",
                    &state.config.colors.header,
                    &state.config.colors.accent,
                ),
                logo_color_row("Logo color    ", &logo_token, &state.config.colors.primary),
                color_row("Label color   ", &state.config.colors.label),
                color_row("Value color   ", &state.config.colors.value),
                color_row("Border color  ", &state.config.colors.border),
                ListItem::new(format!(
                    "Gradient      : {}",
                    shorten_display(&state.config.colors.gradient.join(", "), 22)
                )),
                ListItem::new(format!(
                    "Icon pack     : {}",
                    state.config.general.icon_pack
                )),
                ListItem::new(format!("Bar style     : {}", state.config.bar.style)),
                ListItem::new(format!("Bar width     : {}", state.config.bar.width)),
                ListItem::new(format!(
                    "Color palette : {}",
                    state.config.layout.color_palette_style
                )),
            ];
            (
                " Colors & Style (Left/Right or Enter hex) ",
                items,
                state.selected_color_item,
            )
        }
        TuiTab::Personal => {
            let quote_preview = if state.config.modules_config.custom_quote.trim().is_empty() {
                "(none — press Enter to set)".to_string()
            } else {
                shorten_display(&state.config.modules_config.custom_quote, 22)
            };
            let weather_preview = if state.config.modules_config.weather_city.trim().is_empty() {
                "(auto)".to_string()
            } else {
                state.config.modules_config.weather_city.clone()
            };
            let items = vec![
                ListItem::new(format!("Custom quote  : {quote_preview}")),
                ListItem::new(format!(
                    "Header format : {}",
                    shorten_display(&state.config.layout.header_format, 22)
                )),
                ListItem::new(format!(
                    "Show header   : {}",
                    if state.config.layout.show_header {
                        "on"
                    } else {
                        "off"
                    }
                )),
                ListItem::new(format!(
                    "Countdown lbl : {}",
                    shorten_display(&state.config.modules_config.countdown_label, 22)
                )),
                ListItem::new(format!(
                    "Countdown day : {}",
                    state.config.modules_config.countdown_target
                )),
                ListItem::new(format!("Weather city  : {weather_preview}")),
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
                " Personal & Quote (Enter to edit) ",
                items,
                state.selected_personal_item,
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

fn color_row(label: &str, value: &str) -> ListItem<'static> {
    let rgb = parse_color(value);
    let friendly = COLOR_PRESETS
        .iter()
        .find(|(_, v)| v.eq_ignore_ascii_case(value))
        .map(|(n, _)| format!("{n} ({value})"))
        .unwrap_or_else(|| value.to_string());
    let short = shorten_display(&friendly, 20);
    ListItem::new(Line::from(vec![
        Span::raw(format!("{label}: ")),
        Span::styled("██ ", Style::default().fg(Color::Rgb(rgb.r, rgb.g, rgb.b))),
        Span::raw(short),
    ]))
}

fn header_color_row(label: &str, value: &str, accent: &str) -> ListItem<'static> {
    if value.eq_ignore_ascii_case("gradient") {
        return ListItem::new(format!("{label}: Gradient"));
    }
    if value.eq_ignore_ascii_case("accent") {
        let rgb = parse_color(accent);
        return ListItem::new(Line::from(vec![
            Span::raw(format!("{label}: ")),
            Span::styled("██ ", Style::default().fg(Color::Rgb(rgb.r, rgb.g, rgb.b))),
            Span::raw("Follow Accent"),
        ]));
    }
    color_row(label, value)
}

fn logo_color_row(label: &str, token: &str, primary: &str) -> ListItem<'static> {
    if token.eq_ignore_ascii_case("gradient") {
        return ListItem::new(format!("{label}: Gradient"));
    }
    if token.eq_ignore_ascii_case("original") {
        return ListItem::new(format!("{label}: Original ANSI"));
    }
    if token.eq_ignore_ascii_case("accent") {
        let rgb = parse_color(primary);
        return ListItem::new(Line::from(vec![
            Span::raw(format!("{label}: ")),
            Span::styled("██ ", Style::default().fg(Color::Rgb(rgb.r, rgb.g, rgb.b))),
            Span::raw("Follow Accent"),
        ]));
    }
    color_row(label, token)
}

fn draw_preview(frame: &mut Frame, area: Rect, state: &TuiState) {
    let mut preview_lines: Vec<Line> = Vec::with_capacity(state.preview_cache.lines.len());
    for line in &state.preview_cache.lines {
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
            .title(" Live Preview (drop image here) "),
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
        Span::raw(" "),
        Span::styled(msg, Style::default().fg(Color::Gray)),
    ]));
    frame.render_widget(bar, area);
}

fn draw_modal(frame: &mut Frame, modal: &InputModal) {
    let area = centered_rect(64, 9, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .title(format!(" {} ", modal.title));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .split(inner);

    let hint = Paragraph::new(modal.hint.as_str())
        .style(Style::default().fg(Color::Gray))
        .wrap(Wrap { trim: true });
    frame.render_widget(hint, chunks[0]);

    let mut input_spans = Vec::new();
    if modal.is_color {
        let rgb = parse_color(&modal.buffer);
        input_spans.push(Span::styled(
            " ██ ",
            Style::default().fg(Color::Rgb(rgb.r, rgb.g, rgb.b)),
        ));
    }
    let before: String = modal.buffer.chars().take(modal.cursor).collect();
    let after: String = modal.buffer.chars().skip(modal.cursor).collect();
    input_spans.push(Span::raw(before));
    input_spans.push(Span::styled(
        "|",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    ));
    input_spans.push(Span::raw(after));

    let input_box = Paragraph::new(Line::from(input_spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::White)),
    );
    frame.render_widget(input_box, chunks[1]);

    let footer = Paragraph::new("Enter: apply  |  Esc: cancel  |  Ctrl+U: clear")
        .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(footer, chunks[2]);
}

fn centered_rect(percent_x: u16, height: u16, area: Rect) -> Rect {
    let w = (area.width * percent_x / 100).max(40).min(area.width);
    let h = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

fn shorten_display(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let tail: String = s.chars().skip(count - max_chars + 1).collect();
        format!("…{tail}")
    }
}
