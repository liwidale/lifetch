use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: GeneralConfig,
    pub colors: ColorConfig,
    pub logo: LogoConfig,
    pub layout: LayoutConfig,
    pub bar: BarConfig,
    pub modules_config: ModulesOptions,
    pub sections: Vec<SectionConfig>,
    pub custom_modules: Vec<CustomModuleConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            colors: ColorConfig::default(),
            logo: LogoConfig::default(),
            layout: LayoutConfig::default(),
            bar: BarConfig::default(),
            modules_config: ModulesOptions::default(),
            sections: default_sections(),
            custom_modules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub theme: String,
    pub icon_pack: String,
    pub color_mode: String,
    pub clear_screen: bool,
    pub default_timeout_ms: u64,
    pub network_timeout_ms: u64,
    pub cache_enabled: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            theme: "windows-accent".to_string(),
            icon_pack: "unicode".to_string(),
            color_mode: "auto".to_string(),
            clear_screen: true,
            default_timeout_ms: 800,
            network_timeout_ms: 2000,
            cache_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorConfig {
    pub primary: String,
    pub secondary: String,
    pub accent: String,
    pub header: String,
    pub label: String,
    pub value: String,
    pub border: String,
    pub muted: String,
    pub gradient: Vec<String>,
    pub ok: String,
    pub warn: String,
    pub crit: String,
}

impl Default for ColorConfig {
    fn default() -> Self {
        Self {
            primary: "windows".to_string(),
            secondary: "#818CF8".to_string(),
            accent: "windows".to_string(),
            header: "gradient".to_string(),
            label: "windows".to_string(),
            value: "#E5E7EB".to_string(),
            border: "#4B5563".to_string(),
            muted: "#9CA3AF".to_string(),
            gradient: vec!["#38BDF8".to_string(), "#818CF8".to_string()],
            ok: "#34D399".to_string(),
            warn: "#FBBF24".to_string(),
            crit: "#F87171".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LogoConfig {
    pub source: String,
    pub position: String,
    pub renderer: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub padding_right: usize,
    pub align: String,
    pub color_mode: String,
    pub color: String,
    pub gradient: Vec<String>,
}

impl Default for LogoConfig {
    fn default() -> Self {
        Self {
            source: "builtin:win11".to_string(),
            position: "left".to_string(),
            renderer: "auto".to_string(),
            width: None,
            height: None,
            padding_right: 3,
            align: "top".to_string(),
            color_mode: "gradient".to_string(),
            color: String::new(),
            gradient: vec!["#38BDF8".to_string(), "#818CF8".to_string()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutConfig {
    pub style: String,
    pub border: String,
    pub separator: String,
    pub key_width: KeyWidth,
    pub max_width: Option<usize>,
    pub gap: usize,
    pub show_header: bool,
    pub header_format: String,
    pub header_underline: bool,
    pub color_palette_style: String,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            style: "cards".to_string(),
            border: "rounded".to_string(),
            separator: " │ ".to_string(),
            key_width: KeyWidth::Auto("auto".to_string()),
            max_width: None,
            gap: 0,
            show_header: true,
            header_format: "{user}@{host}".to_string(),
            header_underline: true,
            color_palette_style: "dots".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeyWidth {
    Fixed(usize),
    Auto(String),
}

impl KeyWidth {
    pub fn fixed(&self) -> Option<usize> {
        match self {
            KeyWidth::Fixed(n) => Some(*n),
            KeyWidth::Auto(_) => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BarConfig {
    pub width: usize,
    pub style: String,
    pub filled_char: Option<String>,
    pub empty_char: Option<String>,
    pub show_percent: bool,
    pub color_by_threshold: bool,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            width: 12,
            style: "blocks".to_string(),
            filled_char: None,
            empty_char: None,
            show_percent: false,
            color_by_threshold: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModulesOptions {
    pub weather_city: String,
    pub weather_units: String,
    pub countdown_label: String,
    pub countdown_target: String,
    pub custom_quote: String,
    pub quotes: Vec<String>,
    pub disk_drives: Vec<String>,
    pub hide_virtual_disks: bool,
}

impl Default for ModulesOptions {
    fn default() -> Self {
        Self {
            weather_city: String::new(),
            weather_units: "C".to_string(),
            countdown_label: "New Year".to_string(),
            countdown_target: "2027-01-01".to_string(),
            custom_quote: String::new(),
            quotes: vec![
                "Make it work, make it right, make it fast.".to_string(),
                "Simplicity is prerequisite for reliability.".to_string(),
                "Measure before optimizing.".to_string(),
            ],
            disk_drives: Vec::new(),
            hide_virtual_disks: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SectionConfig {
    pub title: Option<String>,
    pub border: Option<String>,
    pub modules: Vec<ModuleEntry>,
}

impl Default for SectionConfig {
    fn default() -> Self {
        Self {
            title: None,
            border: None,
            modules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ModuleEntry {
    Name(String),
    Detailed(ModuleSpec),
}

impl ModuleEntry {
    pub fn to_spec(&self) -> ModuleSpec {
        match self {
            ModuleEntry::Name(name) => ModuleSpec {
                module_type: name.clone(),
                ..ModuleSpec::default()
            },
            ModuleEntry::Detailed(spec) => spec.clone(),
        }
    }

    pub fn module_type(&self) -> &str {
        match self {
            ModuleEntry::Name(name) => name.as_str(),
            ModuleEntry::Detailed(spec) => spec.module_type.as_str(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        match self {
            ModuleEntry::Name(_) => true,
            ModuleEntry::Detailed(spec) => spec.enabled,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModuleSpec {
    #[serde(rename = "type")]
    pub module_type: String,
    pub format: Option<String>,
    pub label: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub timeout_ms: Option<u64>,
    pub cache_ttl_secs: Option<u64>,
    pub enabled: bool,
}

impl Default for ModuleSpec {
    fn default() -> Self {
        Self {
            module_type: String::new(),
            format: None,
            label: None,
            icon: None,
            color: None,
            timeout_ms: None,
            cache_ttl_secs: None,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomModuleConfig {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub source: String,
    pub command: Option<String>,
    pub shell: String,
    pub env_var: Option<String>,
    pub file_path: Option<String>,
    pub regex: Option<String>,
    pub json_path: Option<String>,
    pub format: Option<String>,
    pub cache_ttl_secs: u64,
    pub timeout_ms: Option<u64>,
}

impl Default for CustomModuleConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: "Custom".to_string(),
            icon: None,
            source: "command".to_string(),
            command: None,
            shell: "cmd".to_string(),
            env_var: None,
            file_path: None,
            regex: None,
            json_path: None,
            format: None,
            cache_ttl_secs: 0,
            timeout_ms: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeBundle {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub colors: ColorConfig,
    pub logo: LogoConfig,
    pub layout: LayoutConfig,
    pub bar: BarConfig,
    #[serde(default)]
    pub icon_pack: Option<String>,
    #[serde(default)]
    pub sections: Option<Vec<SectionConfig>>,
    #[serde(default)]
    pub embedded_logo_art: Option<String>,
}

pub fn default_sections() -> Vec<SectionConfig> {
    vec![
        SectionConfig {
            title: Some("System".to_string()),
            border: None,
            modules: vec![
                ModuleEntry::Name("os".to_string()),
                ModuleEntry::Name("host".to_string()),
                ModuleEntry::Name("kernel".to_string()),
                ModuleEntry::Name("uptime".to_string()),
                ModuleEntry::Name("shell".to_string()),
                ModuleEntry::Name("terminal".to_string()),
                ModuleEntry::Name("packages".to_string()),
                ModuleEntry::Name("win_theme".to_string()),
            ],
        },
        SectionConfig {
            title: Some("Hardware".to_string()),
            border: None,
            modules: vec![
                ModuleEntry::Name("cpu".to_string()),
                ModuleEntry::Name("gpu".to_string()),
                ModuleEntry::Name("memory".to_string()),
                ModuleEntry::Name("disk".to_string()),
                ModuleEntry::Name("display".to_string()),
                ModuleEntry::Name("battery".to_string()),
                ModuleEntry::Name("local_ip".to_string()),
                ModuleEntry::Name("colors".to_string()),
            ],
        },
    ]
}
