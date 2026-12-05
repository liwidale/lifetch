use std::path::PathBuf;

use crate::collector::{collect_all, CollectionResult, BUILTIN_MODULES};
use crate::config::apply_theme_bundle;
use crate::config::schema::{Config, ModuleEntry, SectionConfig, ThemeBundle};
use crate::graphics::builtins::BUILTIN_LOGOS;
use crate::render::icons::IconPack;
use crate::themes::list_all_themes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiTab {
    Themes,
    Logo,
    Modules,
    Style,
}

impl TuiTab {
    pub const ALL: &'static [Self] = &[Self::Themes, Self::Logo, Self::Modules, Self::Style];

    pub fn title(self) -> &'static str {
        match self {
            Self::Themes => "1 Themes",
            Self::Logo => "2 Logo",
            Self::Modules => "3 Modules",
            Self::Style => "4 Style",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Themes => Self::Logo,
            Self::Logo => Self::Modules,
            Self::Modules => Self::Style,
            Self::Style => Self::Themes,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Themes => Self::Style,
            Self::Logo => Self::Themes,
            Self::Modules => Self::Logo,
            Self::Style => Self::Modules,
        }
    }
}

pub const LOGO_POSITIONS: &[&str] = &["left", "right", "top", "none"];
pub const LAYOUT_STYLES: &[&str] = &["cards", "classic", "minimal"];
pub const BORDER_STYLES: &[&str] = &["rounded", "sharp", "double", "thick", "ascii", "none"];
pub const LOGO_COLOR_MODES: &[&str] = &["gradient", "theme", "original"];
pub const BAR_STYLES: &[&str] = &["blocks", "smooth", "thin", "dots", "ascii"];
pub const PALETTE_STYLES: &[&str] = &["dots", "blocks", "diamonds", "bars", "pills", "none"];
pub const ACCENT_PRESETS: &[(&str, &str)] = &[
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
];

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
    pub selected_style_item: usize,
    pub dirty: bool,
    pub confirm_quit: bool,
    pub status_message: String,
    pub module_order: Vec<(String, bool)>,
}

impl TuiState {
    pub fn new(config: Config, config_path: PathBuf, collected: CollectionResult) -> Self {
        let themes = list_all_themes();
        let selected_theme = themes
            .iter()
            .position(|(t, _)| t.name.eq_ignore_ascii_case(&config.general.theme))
            .unwrap_or(0);
        let module_order = build_module_order(&config);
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
            selected_style_item: 0,
            dirty: false,
            confirm_quit: false,
            status_message:
                "Tab: switch pane | Space/Enter: apply | J/K: reorder | s: save | q: quit".into(),
            module_order,
        }
    }

    pub fn move_up(&mut self) {
        self.confirm_quit = false;
        match self.tab {
            TuiTab::Themes => {
                if self.selected_theme > 0 {
                    self.selected_theme -= 1;
                }
            }
            TuiTab::Logo => {
                if self.selected_logo_item > 0 {
                    self.selected_logo_item -= 1;
                }
            }
            TuiTab::Modules => {
                if self.selected_module > 0 {
                    self.selected_module -= 1;
                }
            }
            TuiTab::Style => {
                if self.selected_style_item > 0 {
                    self.selected_style_item -= 1;
                }
            }
        }
    }

    pub fn move_down(&mut self) {
        self.confirm_quit = false;
        match self.tab {
            TuiTab::Themes => {
                if self.selected_theme + 1 < self.themes.len() {
                    self.selected_theme += 1;
                }
            }
            TuiTab::Logo => {
                if self.selected_logo_item < 4 {
                    self.selected_logo_item += 1;
                }
            }
            TuiTab::Modules => {
                if self.selected_module + 1 < self.module_order.len() {
                    self.selected_module += 1;
                }
            }
            TuiTab::Style => {
                if self.selected_style_item < 5 {
                    self.selected_style_item += 1;
                }
            }
        }
    }

    pub fn activate(&mut self, reverse: bool) {
        self.confirm_quit = false;
        match self.tab {
            TuiTab::Themes => {
                if let Some((bundle, _)) = self.themes.get(self.selected_theme).cloned() {
                    apply_theme_bundle(&mut self.config, &bundle, bundle.sections.is_some());
                    self.module_order = build_module_order(&self.config);
                    self.ensure_enabled_modules_collected();
                    self.dirty = true;
                    self.status_message = format!("Applied theme '{}'", bundle.name);
                }
            }
            TuiTab::Logo => {
                match self.selected_logo_item {
                    0 => {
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
                    }
                    1 => {
                        let idx = LOGO_POSITIONS
                            .iter()
                            .position(|p| p.eq_ignore_ascii_case(&self.config.logo.position))
                            .unwrap_or(0);
                        let next = cycle_index(idx, LOGO_POSITIONS.len(), reverse);
                        self.config.logo.position = LOGO_POSITIONS[next].to_string();
                    }
                    2 => {
                        let idx = LAYOUT_STYLES
                            .iter()
                            .position(|s| s.eq_ignore_ascii_case(&self.config.layout.style))
                            .unwrap_or(0);
                        let next = cycle_index(idx, LAYOUT_STYLES.len(), reverse);
                        self.config.layout.style = LAYOUT_STYLES[next].to_string();
                    }
                    3 => {
                        let idx = BORDER_STYLES
                            .iter()
                            .position(|b| b.eq_ignore_ascii_case(&self.config.layout.border))
                            .unwrap_or(0);
                        let next = cycle_index(idx, BORDER_STYLES.len(), reverse);
                        self.config.layout.border = BORDER_STYLES[next].to_string();
                    }
                    _ => {
                        let idx = LOGO_COLOR_MODES
                            .iter()
                            .position(|m| m.eq_ignore_ascii_case(&self.config.logo.color_mode))
                            .unwrap_or(0);
                        let next = cycle_index(idx, LOGO_COLOR_MODES.len(), reverse);
                        self.config.logo.color_mode = LOGO_COLOR_MODES[next].to_string();
                    }
                }
                self.dirty = true;
            }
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
                    self.dirty = true;
                    self.status_message = format!(
                        "{} module '{}'",
                        if now_on { "Enabled" } else { "Disabled" },
                        id_clone
                    );
                }
            }
            TuiTab::Style => {
                match self.selected_style_item {
                    0 => {
                        let cur = IconPack::parse(&self.config.general.icon_pack);
                        let idx = IconPack::ALL.iter().position(|&p| p == cur).unwrap_or(0);
                        let next = cycle_index(idx, IconPack::ALL.len(), reverse);
                        self.config.general.icon_pack = IconPack::ALL[next].as_str().to_string();
                    }
                    1 => {
                        let idx = ACCENT_PRESETS
                            .iter()
                            .position(|(_, val)| {
                                val.eq_ignore_ascii_case(&self.config.colors.accent)
                            })
                            .unwrap_or(0);
                        let next = cycle_index(idx, ACCENT_PRESETS.len(), reverse);
                        let val = ACCENT_PRESETS[next].1.to_string();
                        self.config.colors.accent = val.clone();
                        self.config.colors.primary = val.clone();
                        self.config.colors.label = val;
                    }
                    2 => {
                        let idx = BAR_STYLES
                            .iter()
                            .position(|s| s.eq_ignore_ascii_case(&self.config.bar.style))
                            .unwrap_or(0);
                        let next = cycle_index(idx, BAR_STYLES.len(), reverse);
                        self.config.bar.style = BAR_STYLES[next].to_string();
                    }
                    3 => {
                        let w = if reverse {
                            self.config.bar.width.saturating_sub(2).max(6)
                        } else {
                            (self.config.bar.width + 2).min(24)
                        };
                        self.config.bar.width = w;
                    }
                    4 => {
                        let idx = PALETTE_STYLES
                            .iter()
                            .position(|s| {
                                s.eq_ignore_ascii_case(&self.config.layout.color_palette_style)
                            })
                            .unwrap_or(0);
                        let next = cycle_index(idx, PALETTE_STYLES.len(), reverse);
                        self.config.layout.color_palette_style = PALETTE_STYLES[next].to_string();
                    }
                    _ => {
                        self.config.general.clear_screen = !self.config.general.clear_screen;
                    }
                }
                self.dirty = true;
            }
        }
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
            self.dirty = true;
        } else if !up && idx + 1 < self.module_order.len() {
            self.module_order.swap(idx, idx + 1);
            self.selected_module += 1;
            self.sync_modules_to_config();
            self.dirty = true;
        }
    }

    pub fn reset(&mut self) {
        self.config = self.original.clone();
        self.module_order = build_module_order(&self.config);
        self.dirty = false;
        self.confirm_quit = false;
        self.status_message = "Reverted unsaved changes".into();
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
