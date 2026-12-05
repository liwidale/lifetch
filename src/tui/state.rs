use std::path::{Path, PathBuf};

use crate::collector::dynamic::{collect_countdown, collect_quote};
use crate::collector::{
    collect_all, CacheStatus, CollectStatus, CollectedModule, CollectionResult, BUILTIN_MODULES,
};
use crate::config::apply_theme_bundle;
use crate::config::schema::{Config, ModuleEntry, SectionConfig, ThemeBundle};
use crate::graphics::builtins::BUILTIN_LOGOS;
use crate::render::icons::IconPack;
use crate::render::{render_fetch_with_width, RenderedOutput};
use crate::themes::list_all_themes;
use crate::tui::file_dialog::{logo_source_for_path, normalize_dropped_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiTab {
    Themes,
    Logo,
    Modules,
    Colors,
    Personal,
}

impl TuiTab {
    pub const ALL: &'static [Self] = &[
        Self::Themes,
        Self::Logo,
        Self::Modules,
        Self::Colors,
        Self::Personal,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Themes => "1 Themes",
            Self::Logo => "2 Logo",
            Self::Modules => "3 Modules",
            Self::Colors => "4 Colors",
            Self::Personal => "5 Personal",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Themes => Self::Logo,
            Self::Logo => Self::Modules,
            Self::Modules => Self::Colors,
            Self::Colors => Self::Personal,
            Self::Personal => Self::Themes,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Themes => Self::Personal,
            Self::Logo => Self::Themes,
            Self::Modules => Self::Logo,
            Self::Colors => Self::Modules,
            Self::Personal => Self::Colors,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputTarget {
    LogoPath,
    AccentColor,
    HeaderColor,
    LogoColor,
    LabelColor,
    ValueColor,
    BorderColor,
    GradientStops,
    CustomQuote,
    HeaderFormat,
    CountdownLabel,
    CountdownDate,
    WeatherCity,
}

#[derive(Debug, Clone)]
pub struct InputModal {
    pub target: InputTarget,
    pub title: String,
    pub hint: String,
    pub buffer: String,
    pub cursor: usize,
    pub is_color: bool,
}

impl InputModal {
    pub fn new(
        target: InputTarget,
        title: &str,
        hint: &str,
        initial: String,
        is_color: bool,
    ) -> Self {
        let len = initial.chars().count();
        Self {
            target,
            title: title.to_string(),
            hint: hint.to_string(),
            buffer: initial,
            cursor: len,
            is_color,
        }
    }

    pub fn insert_char(&mut self, ch: char) {
        let byte_idx = self.char_to_byte(self.cursor);
        self.buffer.insert(byte_idx, ch);
        self.cursor += 1;
    }

    pub fn insert_str(&mut self, s: &str) {
        for ch in s.chars() {
            if ch != '\r' && ch != '\n' {
                self.insert_char(ch);
            }
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let start = self.char_to_byte(self.cursor - 1);
        let end = self.char_to_byte(self.cursor);
        self.buffer.replace_range(start..end, "");
        self.cursor -= 1;
    }

    pub fn delete(&mut self) {
        let len = self.buffer.chars().count();
        if self.cursor >= len {
            return;
        }
        let start = self.char_to_byte(self.cursor);
        let end = self.char_to_byte(self.cursor + 1);
        self.buffer.replace_range(start..end, "");
    }

    pub fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        let len = self.buffer.chars().count();
        if self.cursor < len {
            self.cursor += 1;
        }
    }

    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor = self.buffer.chars().count();
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
        self.cursor = 0;
    }

    fn char_to_byte(&self, char_idx: usize) -> usize {
        self.buffer
            .char_indices()
            .nth(char_idx)
            .map(|(b, _)| b)
            .unwrap_or(self.buffer.len())
    }
}

pub const LOGO_POSITIONS: &[&str] = &["left", "right", "top", "none"];
pub const LOGO_RENDERERS: &[&str] = &["auto", "halfblock", "sixel"];
pub const LAYOUT_STYLES: &[&str] = &["cards", "classic", "minimal"];
pub const BORDER_STYLES: &[&str] = &["rounded", "sharp", "double", "thick", "ascii", "none"];
pub const LOGO_COLOR_MODES: &[&str] = &["gradient", "theme", "original"];
pub const BAR_STYLES: &[&str] = &["blocks", "smooth", "thin", "dots", "ascii"];
pub const PALETTE_STYLES: &[&str] = &["dots", "blocks", "diamonds", "bars", "pills", "none"];
pub const COLOR_PRESETS: &[(&str, &str)] = &[
    ("Windows DWM", "windows"),
    ("Sky Blue", "#38BDF8"),
    ("Catppuccin Mauve", "#CBA6F7"),
    ("Tokyo Cyan", "#7DCFFF"),
    ("Gruvbox Amber", "#FABD2F"),
    ("Dracula Pink", "#FF79C6"),
    ("Nord Frost", "#88C0D0"),
    ("Copper Accent", "#A87855"),
    ("Emerald", "#34D399"),
    ("Crimson", "#F87171"),
    ("Soft White", "#E5E7EB"),
    ("Slate Border", "#4B5563"),
];

pub const LOGO_ITEMS_COUNT: usize = 9;
pub const COLOR_ITEMS_COUNT: usize = 11;
pub const PERSONAL_ITEMS_COUNT: usize = 7;

pub struct TuiState {
    pub tab: TuiTab,
    pub config: Config,
    pub original: Config,
    pub config_path: PathBuf,
    pub collected: CollectionResult,
    pub themes: Vec<(ThemeBundle, bool)>,
    pub selected_theme: usize,
    pub selected_logo_item: usize,
    pub selected_module: usize,
    pub selected_color_item: usize,
    pub selected_personal_item: usize,
    pub dirty: bool,
    pub confirm_quit: bool,
    pub status_message: String,
    pub module_order: Vec<(String, bool)>,
    pub modal: Option<InputModal>,
    pub preview_cache: RenderedOutput,
    pub preview_dirty: bool,
    pub preview_cols: usize,
    pub request_file_picker: bool,
}

impl TuiState {
    pub fn new(config: Config, config_path: PathBuf, collected: CollectionResult) -> Self {
        let themes = list_all_themes();
        let selected_theme = themes
            .iter()
            .position(|(t, _)| t.name.eq_ignore_ascii_case(&config.general.theme))
            .unwrap_or(0);
        let module_order = build_module_order(&config);
        let preview_cache = render_fetch_with_width(&config, &collected, None, false, Some(72));
        Self {
            tab: TuiTab::Themes,
            original: config.clone(),
            config,
            config_path,
            collected,
            themes,
            selected_theme,
            selected_logo_item: 0,
            selected_module: 0,
            selected_color_item: 0,
            selected_personal_item: 0,
            dirty: false,
            confirm_quit: false,
            status_message:
                "Drag & drop image onto window | Click/1-5: tabs | Enter: edit | s: save | q: quit"
                    .into(),
            module_order,
            modal: None,
            preview_cache,
            preview_dirty: false,
            preview_cols: 72,
            request_file_picker: false,
        }
    }

    pub fn ensure_preview(&mut self, avail_cols: usize) {
        let cols = avail_cols.max(30);
        if self.preview_dirty || self.preview_cols != cols {
            self.preview_cols = cols;
            self.preview_cache =
                render_fetch_with_width(&self.config, &self.collected, None, false, Some(cols));
            self.preview_dirty = false;
        }
    }

    pub fn selected_index(&self) -> usize {
        match self.tab {
            TuiTab::Themes => self.selected_theme,
            TuiTab::Logo => self.selected_logo_item,
            TuiTab::Modules => self.selected_module,
            TuiTab::Colors => self.selected_color_item,
            TuiTab::Personal => self.selected_personal_item,
        }
    }

    pub fn current_list_len(&self) -> usize {
        match self.tab {
            TuiTab::Themes => self.themes.len(),
            TuiTab::Logo => LOGO_ITEMS_COUNT,
            TuiTab::Modules => self.module_order.len(),
            TuiTab::Colors => COLOR_ITEMS_COUNT,
            TuiTab::Personal => PERSONAL_ITEMS_COUNT,
        }
    }

    pub fn set_selected(&mut self, idx: usize) {
        let max = self.current_list_len().saturating_sub(1);
        let clamped = idx.min(max);
        match self.tab {
            TuiTab::Themes => self.selected_theme = clamped,
            TuiTab::Logo => self.selected_logo_item = clamped,
            TuiTab::Modules => self.selected_module = clamped,
            TuiTab::Colors => self.selected_color_item = clamped,
            TuiTab::Personal => self.selected_personal_item = clamped,
        }
    }

    pub fn move_up(&mut self) {
        self.confirm_quit = false;
        let cur = self.selected_index();
        if cur > 0 {
            self.set_selected(cur - 1);
        }
    }

    pub fn move_down(&mut self) {
        self.confirm_quit = false;
        let cur = self.selected_index();
        if cur + 1 < self.current_list_len() {
            self.set_selected(cur + 1);
        }
    }

    pub fn activate(&mut self, reverse: bool, open_editor: bool) {
        self.confirm_quit = false;
        match self.tab {
            TuiTab::Themes => {
                if let Some((bundle, _)) = self.themes.get(self.selected_theme).cloned() {
                    apply_theme_bundle(&mut self.config, &bundle, bundle.sections.is_some());
                    self.module_order = build_module_order(&self.config);
                    self.ensure_enabled_modules_collected();
                    self.mark_changed(format!("Applied theme '{}'", bundle.name));
                }
            }
            TuiTab::Logo => match self.selected_logo_item {
                0 => {
                    self.request_file_picker = true;
                }
                1 => {
                    self.modal = Some(InputModal::new(
                        InputTarget::LogoPath,
                        "Custom logo image or art file",
                        "Paste or type a path to PNG/JPG/WebP/TXT/ANS (or drag & drop file)",
                        self.config.logo.source.clone(),
                        false,
                    ));
                }
                2 => {
                    let current = self
                        .config
                        .logo
                        .source
                        .strip_prefix("builtin:")
                        .unwrap_or(&self.config.logo.source);
                    let idx = BUILTIN_LOGOS
                        .iter()
                        .position(|(id, _, _)| id.eq_ignore_ascii_case(current))
                        .unwrap_or(0);
                    let next = cycle_index(idx, BUILTIN_LOGOS.len(), reverse);
                    self.config.logo.source = format!("builtin:{}", BUILTIN_LOGOS[next].0);
                    self.mark_changed(format!("Logo set to {}", BUILTIN_LOGOS[next].0));
                }
                3 => {
                    let cur = self.config.logo.width.unwrap_or(32);
                    let next = if reverse {
                        cur.saturating_sub(2).max(12)
                    } else {
                        (cur + 2).min(64)
                    };
                    self.config.logo.width = Some(next);
                    self.mark_changed(format!("Logo image width set to {next} cols"));
                }
                4 => {
                    let idx = LOGO_POSITIONS
                        .iter()
                        .position(|p| p.eq_ignore_ascii_case(&self.config.logo.position))
                        .unwrap_or(0);
                    let next = cycle_index(idx, LOGO_POSITIONS.len(), reverse);
                    self.config.logo.position = LOGO_POSITIONS[next].to_string();
                    self.mark_changed(format!("Logo position: {}", self.config.logo.position));
                }
                5 => {
                    let idx = LOGO_RENDERERS
                        .iter()
                        .position(|r| r.eq_ignore_ascii_case(&self.config.logo.renderer))
                        .unwrap_or(0);
                    let next = cycle_index(idx, LOGO_RENDERERS.len(), reverse);
                    self.config.logo.renderer = LOGO_RENDERERS[next].to_string();
                    self.mark_changed(format!("Logo renderer: {}", self.config.logo.renderer));
                }
                6 => {
                    let idx = LAYOUT_STYLES
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(&self.config.layout.style))
                        .unwrap_or(0);
                    let next = cycle_index(idx, LAYOUT_STYLES.len(), reverse);
                    self.config.layout.style = LAYOUT_STYLES[next].to_string();
                    self.mark_changed(format!("Layout style: {}", self.config.layout.style));
                }
                7 => {
                    let idx = BORDER_STYLES
                        .iter()
                        .position(|b| b.eq_ignore_ascii_case(&self.config.layout.border))
                        .unwrap_or(0);
                    let next = cycle_index(idx, BORDER_STYLES.len(), reverse);
                    self.config.layout.border = BORDER_STYLES[next].to_string();
                    self.mark_changed(format!("Border style: {}", self.config.layout.border));
                }
                _ => {
                    let idx = LOGO_COLOR_MODES
                        .iter()
                        .position(|m| m.eq_ignore_ascii_case(&self.config.logo.color_mode))
                        .unwrap_or(0);
                    let next = cycle_index(idx, LOGO_COLOR_MODES.len(), reverse);
                    self.config.logo.color_mode = LOGO_COLOR_MODES[next].to_string();
                    self.mark_changed(format!("Logo coloring: {}", self.config.logo.color_mode));
                }
            },
            TuiTab::Modules => {
                if let Some((id, enabled)) = self.module_order.get_mut(self.selected_module) {
                    *enabled = !*enabled;
                    let id_clone = id.clone();
                    let now_on = *enabled;
                    self.sync_modules_to_config();
                    if now_on
                        && id_clone != "colors"
                        && !self.collected.modules.contains_key(&id_clone)
                    {
                        self.ensure_enabled_modules_collected();
                    }
                    self.mark_changed(format!(
                        "{} module '{}'",
                        if now_on { "Enabled" } else { "Disabled" },
                        id_clone
                    ));
                }
            }
            TuiTab::Colors => match self.selected_color_item {
                0 => {
                    if open_editor {
                        self.modal = Some(InputModal::new(
                            InputTarget::AccentColor,
                            "Custom accent color",
                            "Enter #RRGGBB, color name (cyan, orange, pink) or 'windows'",
                            self.config.colors.accent.clone(),
                            true,
                        ));
                    } else {
                        let val = cycle_color(&self.config.colors.accent, reverse);
                        self.config.colors.accent = val.clone();
                        self.config.colors.primary = val.clone();
                        self.config.colors.label = val.clone();
                        self.mark_changed(format!("Accent color: {val}"));
                    }
                }
                1 => {
                    if open_editor {
                        self.modal = Some(InputModal::new(
                            InputTarget::HeaderColor,
                            "Custom header color",
                            "Enter #RRGGBB, color name, 'gradient', 'accent' or 'windows'",
                            self.config.colors.header.clone(),
                            true,
                        ));
                    } else {
                        let val = cycle_header_color(&self.config.colors.header, reverse);
                        self.config.colors.header = val.clone();
                        self.mark_changed(format!("Header color: {val}"));
                    }
                }
                2 => {
                    if open_editor {
                        let initial =
                            if self.config.logo.color_mode.eq_ignore_ascii_case("gradient") {
                                "gradient".to_string()
                            } else if self.config.logo.color_mode.eq_ignore_ascii_case("original") {
                                "original".to_string()
                            } else if !self.config.logo.color.is_empty() {
                                self.config.logo.color.clone()
                            } else {
                                self.config.colors.primary.clone()
                            };
                        self.modal = Some(InputModal::new(
                            InputTarget::LogoColor,
                            "Custom ASCII logo color",
                            "Enter #RRGGBB, color name, 'gradient', 'original', 'accent' or 'windows'",
                            initial,
                            true,
                        ));
                    } else {
                        let current = current_logo_color_token(&self.config);
                        let next = cycle_logo_color(&current, reverse);
                        apply_logo_color_token(&mut self.config, &next);
                        self.mark_changed(format!("Logo color: {next}"));
                    }
                }
                3 => {
                    if open_editor {
                        self.modal = Some(InputModal::new(
                            InputTarget::LabelColor,
                            "Custom label color",
                            "Enter #RRGGBB, color name or 'windows'",
                            self.config.colors.label.clone(),
                            true,
                        ));
                    } else {
                        let val = cycle_color(&self.config.colors.label, reverse);
                        self.config.colors.label = val.clone();
                        self.mark_changed(format!("Label color: {val}"));
                    }
                }
                4 => {
                    if open_editor {
                        self.modal = Some(InputModal::new(
                            InputTarget::ValueColor,
                            "Custom value text color",
                            "Enter #RRGGBB or color name (e.g. #E5E7EB, white)",
                            self.config.colors.value.clone(),
                            true,
                        ));
                    } else {
                        let val = cycle_color(&self.config.colors.value, reverse);
                        self.config.colors.value = val.clone();
                        self.mark_changed(format!("Value color: {val}"));
                    }
                }
                5 => {
                    if open_editor {
                        self.modal = Some(InputModal::new(
                            InputTarget::BorderColor,
                            "Custom border color",
                            "Enter #RRGGBB or color name (e.g. #4B5563)",
                            self.config.colors.border.clone(),
                            true,
                        ));
                    } else {
                        let val = cycle_color(&self.config.colors.border, reverse);
                        self.config.colors.border = val.clone();
                        self.mark_changed(format!("Border color: {val}"));
                    }
                }
                6 => {
                    let current = self.config.colors.gradient.join(", ");
                    self.modal = Some(InputModal::new(
                        InputTarget::GradientStops,
                        "Custom gradient colors",
                        "Comma-separated hex stops (e.g. #FF2A85, #FCEE09, #00F0FF)",
                        current,
                        false,
                    ));
                }
                7 => {
                    let cur = IconPack::parse(&self.config.general.icon_pack);
                    let idx = IconPack::ALL.iter().position(|&p| p == cur).unwrap_or(0);
                    let next = cycle_index(idx, IconPack::ALL.len(), reverse);
                    self.config.general.icon_pack = IconPack::ALL[next].as_str().to_string();
                    self.mark_changed(format!("Icon pack: {}", self.config.general.icon_pack));
                }
                8 => {
                    let idx = BAR_STYLES
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(&self.config.bar.style))
                        .unwrap_or(0);
                    let next = cycle_index(idx, BAR_STYLES.len(), reverse);
                    self.config.bar.style = BAR_STYLES[next].to_string();
                    self.mark_changed(format!("Bar style: {}", self.config.bar.style));
                }
                9 => {
                    let w = if reverse {
                        self.config.bar.width.saturating_sub(2).max(6)
                    } else {
                        (self.config.bar.width + 2).min(24)
                    };
                    self.config.bar.width = w;
                    self.mark_changed(format!("Bar width: {w}"));
                }
                _ => {
                    let idx = PALETTE_STYLES
                        .iter()
                        .position(|s| {
                            s.eq_ignore_ascii_case(&self.config.layout.color_palette_style)
                        })
                        .unwrap_or(0);
                    let next = cycle_index(idx, PALETTE_STYLES.len(), reverse);
                    self.config.layout.color_palette_style = PALETTE_STYLES[next].to_string();
                    self.mark_changed(format!(
                        "Color palette: {}",
                        self.config.layout.color_palette_style
                    ));
                }
            },
            TuiTab::Personal => match self.selected_personal_item {
                0 => {
                    self.modal = Some(InputModal::new(
                        InputTarget::CustomQuote,
                        "Custom quote",
                        "Type any quote (leave empty to hide or use default list)",
                        self.config.modules_config.custom_quote.clone(),
                        false,
                    ));
                }
                1 => {
                    self.modal = Some(InputModal::new(
                        InputTarget::HeaderFormat,
                        "Header text format",
                        "Supports {user} and {host} or any custom title",
                        self.config.layout.header_format.clone(),
                        false,
                    ));
                }
                2 => {
                    self.config.layout.show_header = !self.config.layout.show_header;
                    self.mark_changed(format!(
                        "Show header: {}",
                        if self.config.layout.show_header {
                            "on"
                        } else {
                            "off"
                        }
                    ));
                }
                3 => {
                    self.modal = Some(InputModal::new(
                        InputTarget::CountdownLabel,
                        "Countdown label",
                        "Event label displayed next to day counter",
                        self.config.modules_config.countdown_label.clone(),
                        false,
                    ));
                }
                4 => {
                    self.modal = Some(InputModal::new(
                        InputTarget::CountdownDate,
                        "Countdown target date",
                        "Format: YYYY-MM-DD (e.g. 2027-01-01)",
                        self.config.modules_config.countdown_target.clone(),
                        false,
                    ));
                }
                5 => {
                    self.modal = Some(InputModal::new(
                        InputTarget::WeatherCity,
                        "Weather city",
                        "City name (or leave empty for automatic IP location)",
                        self.config.modules_config.weather_city.clone(),
                        false,
                    ));
                }
                _ => {
                    self.config.general.clear_screen = !self.config.general.clear_screen;
                    self.mark_changed(format!(
                        "Clear screen: {}",
                        if self.config.general.clear_screen {
                            "on"
                        } else {
                            "off"
                        }
                    ));
                }
            },
        }
    }

    pub fn commit_modal(&mut self) {
        let Some(modal) = self.modal.take() else {
            return;
        };
        let value = modal.buffer.trim().to_string();
        match modal.target {
            InputTarget::LogoPath => {
                if let Some(p) = normalize_dropped_path(&value) {
                    self.apply_logo_file(&p);
                } else if !value.is_empty() {
                    self.config.logo.source = value.clone();
                    self.mark_changed(format!("Logo source updated to '{value}'"));
                }
            }
            InputTarget::AccentColor => {
                if !value.is_empty() {
                    self.config.colors.accent = value.clone();
                    self.config.colors.primary = value.clone();
                    self.config.colors.label = value.clone();
                    self.mark_changed(format!("Accent color set to {value}"));
                }
            }
            InputTarget::HeaderColor => {
                if !value.is_empty() {
                    self.config.colors.header = value.clone();
                    self.mark_changed(format!("Header color set to {value}"));
                }
            }
            InputTarget::LogoColor => {
                if !value.is_empty() {
                    apply_logo_color_token(&mut self.config, &value);
                    self.mark_changed(format!("ASCII logo color set to {value}"));
                }
            }
            InputTarget::LabelColor => {
                if !value.is_empty() {
                    self.config.colors.label = value.clone();
                    self.mark_changed(format!("Label color set to {value}"));
                }
            }
            InputTarget::ValueColor => {
                if !value.is_empty() {
                    self.config.colors.value = value.clone();
                    self.mark_changed(format!("Value color set to {value}"));
                }
            }
            InputTarget::BorderColor => {
                if !value.is_empty() {
                    self.config.colors.border = value.clone();
                    self.mark_changed(format!("Border color set to {value}"));
                }
            }
            InputTarget::GradientStops => {
                let stops: Vec<String> = value
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !stops.is_empty() {
                    self.config.colors.gradient = stops.clone();
                    self.config.logo.gradient = stops.clone();
                    self.mark_changed(format!("Gradient updated ({} stops)", stops.len()));
                }
            }
            InputTarget::CustomQuote => {
                self.config.modules_config.custom_quote = value.clone();
                if !value.is_empty() {
                    self.enable_module_by_id("quote");
                }
                self.refresh_dynamic_module("quote");
                let msg = if value.is_empty() {
                    "Cleared custom quote".to_string()
                } else {
                    "Updated custom quote and enabled quote module".to_string()
                };
                self.mark_changed(msg);
            }
            InputTarget::HeaderFormat => {
                if !value.is_empty() {
                    self.config.layout.header_format = value;
                    self.mark_changed("Updated header format".to_string());
                }
            }
            InputTarget::CountdownLabel => {
                if !value.is_empty() {
                    self.config.modules_config.countdown_label = value;
                    self.enable_module_by_id("countdown");
                    self.refresh_dynamic_module("countdown");
                    self.mark_changed("Updated countdown label".to_string());
                }
            }
            InputTarget::CountdownDate => {
                if !value.is_empty() {
                    self.config.modules_config.countdown_target = value;
                    self.enable_module_by_id("countdown");
                    self.refresh_dynamic_module("countdown");
                    self.mark_changed("Updated countdown date".to_string());
                }
            }
            InputTarget::WeatherCity => {
                self.config.modules_config.weather_city = value;
                self.mark_changed("Updated weather city".to_string());
            }
        }
    }

    pub fn handle_dropped_text(&mut self, raw: &str) -> bool {
        if let Some(modal) = &mut self.modal {
            let cleaned = raw
                .trim()
                .strip_prefix("& ")
                .unwrap_or(raw.trim())
                .trim_matches(|c| c == '"' || c == '\'');
            modal.insert_str(cleaned);
            return true;
        }
        if let Some(path) = normalize_dropped_path(raw) {
            self.apply_logo_file(&path);
            return true;
        }
        false
    }

    pub fn apply_logo_file(&mut self, path: &Path) {
        let source = logo_source_for_path(path);
        self.config.logo.source = source;
        if self.config.logo.position.eq_ignore_ascii_case("none") {
            self.config.logo.position = "left".to_string();
        }
        if self.config.logo.width.is_none() {
            self.config.logo.width = Some(32);
        }
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        self.mark_changed(format!("Loaded logo file '{name}' (press s to save)"));
    }

    pub fn reorder_module(&mut self, up: bool) {
        if self.tab != TuiTab::Modules || self.module_order.len() < 2 {
            return;
        }
        let idx = self.selected_module;
        if up && idx > 0 {
            self.module_order.swap(idx, idx - 1);
            self.selected_module -= 1;
            self.sync_modules_to_config();
            self.mark_changed("Moved module up".into());
        } else if !up && idx + 1 < self.module_order.len() {
            self.module_order.swap(idx, idx + 1);
            self.selected_module += 1;
            self.sync_modules_to_config();
            self.mark_changed("Moved module down".into());
        }
    }

    pub fn reset(&mut self) {
        self.config = self.original.clone();
        self.module_order = build_module_order(&self.config);
        self.refresh_dynamic_module("quote");
        self.refresh_dynamic_module("countdown");
        self.dirty = false;
        self.confirm_quit = false;
        self.preview_dirty = true;
        self.status_message = "Reverted unsaved changes".into();
    }

    fn mark_changed(&mut self, msg: String) {
        self.dirty = true;
        self.preview_dirty = true;
        self.status_message = msg;
    }

    fn enable_module_by_id(&mut self, id: &str) {
        if let Some((_, on)) = self.module_order.iter_mut().find(|(m, _)| m == id) {
            if !*on {
                *on = true;
                self.sync_modules_to_config();
            }
        }
    }

    fn refresh_dynamic_module(&mut self, id: &str) {
        let data = match id {
            "quote" => collect_quote(&self.config.modules_config),
            "countdown" => collect_countdown(&self.config.modules_config),
            _ => return,
        };
        let status = if data.is_some() {
            CollectStatus::Ok
        } else {
            CollectStatus::Hidden
        };
        self.collected.modules.insert(
            id.to_string(),
            CollectedModule {
                id: id.to_string(),
                data,
                duration_ms: 0.01,
                cache_status: CacheStatus::Miss,
                status,
            },
        );
    }

    fn sync_modules_to_config(&mut self) {
        let enabled_entries: Vec<ModuleEntry> = self
            .module_order
            .iter()
            .filter(|(_, on)| *on)
            .map(|(id, _)| ModuleEntry::Name(id.clone()))
            .collect();

        let split = (enabled_entries.len() + 1) / 2;
        if enabled_entries.len() > 6 {
            self.config.sections = vec![
                SectionConfig {
                    title: Some("System".into()),
                    border: None,
                    modules: enabled_entries[..split].to_vec(),
                },
                SectionConfig {
                    title: Some("Hardware & Environment".into()),
                    border: None,
                    modules: enabled_entries[split..].to_vec(),
                },
            ];
        } else {
            self.config.sections = vec![SectionConfig {
                title: Some("System".into()),
                border: None,
                modules: enabled_entries,
            }];
        }
    }

    fn ensure_enabled_modules_collected(&mut self) {
        let missing = self.config.sections.iter().any(|s| {
            s.modules.iter().any(|m| {
                let t = m.module_type();
                m.is_enabled() && t != "colors" && !self.collected.modules.contains_key(t)
            })
        });
        if missing {
            let fresh = collect_all(&self.config, false);
            for (k, v) in fresh.modules {
                self.collected.modules.entry(k).or_insert(v);
            }
        }
    }
}

fn cycle_color(current: &str, reverse: bool) -> String {
    let idx = COLOR_PRESETS
        .iter()
        .position(|(_, v)| v.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    let next = cycle_index(idx, COLOR_PRESETS.len(), reverse);
    COLOR_PRESETS[next].1.to_string()
}

fn cycle_header_color(current: &str, reverse: bool) -> String {
    let mut opts: Vec<&str> = Vec::with_capacity(COLOR_PRESETS.len() + 2);
    opts.push("gradient");
    opts.push("accent");
    for (_, v) in COLOR_PRESETS {
        opts.push(v);
    }
    let idx = opts
        .iter()
        .position(|v| v.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    let next = cycle_index(idx, opts.len(), reverse);
    opts[next].to_string()
}

pub fn current_logo_color_token(config: &Config) -> String {
    if config.logo.color_mode.eq_ignore_ascii_case("gradient") {
        "gradient".to_string()
    } else if config.logo.color_mode.eq_ignore_ascii_case("original") {
        "original".to_string()
    } else if config.logo.color.trim().is_empty() {
        "accent".to_string()
    } else {
        config.logo.color.clone()
    }
}

fn cycle_logo_color(current: &str, reverse: bool) -> String {
    let mut opts: Vec<&str> = Vec::with_capacity(COLOR_PRESETS.len() + 3);
    opts.push("gradient");
    opts.push("accent");
    opts.push("original");
    for (_, v) in COLOR_PRESETS {
        opts.push(v);
    }
    let idx = opts
        .iter()
        .position(|v| v.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    let next = cycle_index(idx, opts.len(), reverse);
    opts[next].to_string()
}

fn apply_logo_color_token(config: &mut Config, token: &str) {
    let trimmed = token.trim();
    if trimmed.eq_ignore_ascii_case("gradient") {
        config.logo.color_mode = "gradient".to_string();
        config.logo.color.clear();
    } else if trimmed.eq_ignore_ascii_case("original") {
        config.logo.color_mode = "original".to_string();
        config.logo.color.clear();
    } else if trimmed.eq_ignore_ascii_case("accent") || trimmed.eq_ignore_ascii_case("primary") {
        config.logo.color_mode = "theme".to_string();
        config.logo.color.clear();
    } else {
        config.logo.color_mode = "theme".to_string();
        config.logo.color = trimmed.to_string();
    }
}

fn cycle_index(current: usize, len: usize, reverse: bool) -> usize {
    if len == 0 {
        return 0;
    }
    if reverse {
        if current == 0 {
            len - 1
        } else {
            current - 1
        }
    } else {
        (current + 1) % len
    }
}

fn build_module_order(config: &Config) -> Vec<(String, bool)> {
    let mut list: Vec<(String, bool)> = Vec::new();
    for section in &config.sections {
        for entry in &section.modules {
            let id = entry.module_type().to_string();
            if !list.iter().any(|(existing, _)| existing == &id) {
                list.push((id, entry.is_enabled()));
            }
        }
    }
    for info in BUILTIN_MODULES {
        if !list.iter().any(|(existing, _)| existing == info.id) {
            list.push((info.id.to_string(), false));
        }
    }
    list
}
